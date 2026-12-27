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
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.EpicInstall
import io.github.spetnaz971.directec.core.EpicProduct
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.epicKey
import io.github.spetnaz971.directec.data.weightKey
import kotlinx.coroutines.delay

@Composable
internal fun EpicList(model: AppModel, header: LazyListScope.() -> Unit) {
    val installed by model.epicInstalls.collectAsStateWithLifecycle()
    val owned by model.epicAccount.games.collectAsStateWithLifecycle()
    val sizes by model.epicAccount.sizes.collectAsStateWithLifecycle()
    val games by model.library.games.collectAsStateWithLifecycle()
    val downloads by model.downloads.list.collectAsStateWithLifecycle()
    val searched = rememberTextFieldState()
    val search = searched.content
    LaunchedEffect(Unit) { model.refreshEpic() }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        header()
        val byKey = downloads.associateBy { it.order.key }
        item(key = "account") { EpicAccountPanel(model) }
        items(installed, key = { epicKey(it.game.app) }) { one ->
            val key = epicKey(one.game.app)
            InstalledRow(model, one, games.find { it.id == key }, owned.find { it.app == one.game.app }, byKey[key])
        }
        val present = installed.map { it.game.app }.toSet()
        val others = owned.filter { it.app !in present }
        val found = others.filter { isFound(search, it.name) }.sortedBy { epicKey(it.app) !in byKey }
        if (others.isNotEmpty()) item(key = "library") { Text(tr("Bibliothèque"), style = MaterialTheme.typography.titleLarge) }
        if (others.size >= LONG_LIST) item(key = "search") { SearchField(searched) }
        if (others.isNotEmpty() && found.isEmpty()) item(key = "nothing") { NothingFound(search) }
        items(found, key = { epicKey(it.app) }) { game ->
            ProductRow(model, game, sizes[weightKey(game)], byKey[epicKey(game.app)])
        }
    }
}

@Composable
private fun EpicAccountPanel(model: AppModel) {
    val state by model.epicAccount.state.collectAsStateWithLifecycle()
    val account = (state as? SignIn.In)?.account
    val signIn = { model.open(Screen.EpicSignIn) }
    Panel(Modifier.fillMaxWidth()) {
        BoxWithConstraints {
            val isNarrow = maxWidth < NARROW
            when {
                account != null -> EpicAccountOf(model, account, isNarrow)
                isNarrow -> Column(
                    Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally,
                ) {
                    EpicLogo(EPIC_LOGO, Modifier.padding(bottom = 6.dp))
                    EpicWelcome(state, TextAlign.Center) { ActionButton(tr("Se connecter"), signIn, Modifier.fillMaxWidth(), isMain = true, isEnabled = it) }
                }
                else -> Row(
                    Modifier.fillMaxWidth().padding(start = 28.dp, end = 12.dp, top = 10.dp, bottom = 10.dp),
                    Arrangement.spacedBy(48.dp), Alignment.CenterVertically,
                ) {
                    EpicLogo(EPIC_LOGO)
                    Column(Modifier.weight(1f), Arrangement.spacedBy(10.dp)) {
                        EpicWelcome(state, TextAlign.Start) { ActionButton(tr("Se connecter"), signIn, isMain = true, isEnabled = it) }
                    }
                }
            }
        }
    }
}

@Composable
private fun EpicWelcome(state: SignIn, align: TextAlign, button: @Composable (isEnabled: Boolean) -> Unit) {
    Text(tr("Ton compte Epic Games"), textAlign = align, style = MaterialTheme.typography.titleLarge)
    Text(tr("Retrouve ta bibliothèque et installe tes jeux sans quitter DirectEC."), textAlign = align)
    button(state == SignIn.Out)
    if (state == SignIn.Asking) ProgressLine(null)
    val help = tr("La connexion se fait sur la page officielle d'Epic Games.") + "\n" + tr("DirectEC n'est ni édité ni approuvé par Epic Games.")
    Text(help, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = align, style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun EpicAccountOf(model: AppModel, account: String, isNarrow: Boolean) {
    val name = @Composable {
        Column {
            Text(account, style = MaterialTheme.typography.titleLarge)
            Help(tr("Connecté"))
        }
    }
    val actions = @Composable {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(tr("Actualiser la bibliothèque"), { model.refreshEpicGames() })
            ActionButton(tr("Se déconnecter"), { model.leaveEpic() })
        }
    }
    if (isNarrow) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Row(Modifier.padding(start = 6.dp), Arrangement.spacedBy(24.dp), Alignment.CenterVertically) {
                EpicLogo(EPIC_LOGO)
                name()
            }
            actions()
        }
    } else {
        Row(Modifier.fillMaxWidth().padding(start = 8.dp), Arrangement.spacedBy(28.dp), Alignment.CenterVertically) {
            EpicLogo(EPIC_LOGO)
            Column(Modifier.weight(1f), Arrangement.spacedBy(14.dp)) {
                name()
                actions()
            }
        }
    }
}

private val EPIC_LOGO = 52.dp

private val NARROW = 440.dp

@Composable
private fun InstalledRow(model: AppModel, one: EpicInstall, game: Game?, owned: EpicProduct?, download: Download?) = Panel(Modifier.fillMaxWidth()) {
    var isManaged by rememberSaveable { mutableStateOf(false) }
    if (isManaged) EpicGameDialog(model, one, owned) { isManaged = false }
    val actions = @Composable {
        if (game != null) ActionButton(tr("Ouvrir"), { model.open(Screen.GamePage(game.id)) })
        IconAction(R.drawable.ic_options, tr("Gérer {0}", one.game.name), { isManaged = true })
    }
    BoxWithConstraints {
        val isNarrow = maxWidth < NARROW
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            EpicCover(model, one.game)
            Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
                Text(one.game.name, style = MaterialTheme.typography.titleMedium)
                if (download != null) {
                    DownloadProgress(download)
                } else {
                    if (isOld(one, owned)) Badge(tr("Mise à jour disponible"))
                    Help(readableSize(one.bytes))
                }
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
private fun EpicCover(model: AppModel, game: EpicProduct) {
    val picture by produceState<String?>(null, game.cover) { value = model.coverOf(game)?.path }
    FileCover(model.covers, game.name, picture, Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small))
}

@Composable
private fun ProductRow(model: AppModel, game: EpicProduct, bytes: Long?, download: Download?) = Panel(Modifier.fillMaxWidth()) {
    LaunchedEffect(weightKey(game)) {
        delay(SETTLED_MS)
        model.weigh(game)
    }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        EpicCover(model, game)
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            Text(game.name, style = MaterialTheme.typography.titleMedium)
            when {
                download != null -> DownloadProgress(download)
                game.otherLauncher != null -> Help(tr("S'installe avec le lanceur de son éditeur."))
                bytes != null -> Help(readableSize(bytes))
            }
        }
        when {
            download != null -> DownloadActions(model, download)
            game.otherLauncher == null -> InstallButton(model, game.name, bytes) { model.download(game, on = it) }
        }
    }
}

private const val SETTLED_MS = 300L

private fun isOld(one: EpicInstall, owned: EpicProduct?) = owned != null && owned.version != one.version

@Composable
private fun EpicGameDialog(model: AppModel, one: EpicInstall, owned: EpicProduct?, onClose: () -> Unit) = Window(
    onDismissRequest = onClose,
    title = { Text(one.game.name) },
    text = {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (owned != null) {
                if (isOld(one, owned)) {
                    ActionButton(
                        tr("Mettre à jour"),
                        {
                            model.download(owned, one)
                            onClose()
                        },
                        Modifier.fillMaxWidth(), isMain = true,
                    )
                }
                ActionButton(
                    tr("Vérifier les fichiers"),
                    {
                        model.download(owned, one, isRepair = true)
                        onClose()
                    },
                    Modifier.fillMaxWidth(),
                )
                Help(tr("Relit tout le jeu et remplace les fichiers endommagés."))
            }
            ActionButton(
                tr("Désinstaller"),
                {
                    model.uninstall(one)
                    onClose()
                },
                Modifier.fillMaxWidth(),
                icon = R.drawable.ic_delete,
            )
            Help(tr("Libère {0}. Une copie de tes sauvegardes reste dans DirectEC.", readableSize(one.bytes)))
        }
    },
    confirmButton = { ActionButton(tr("Fermer"), onClose) },
)
