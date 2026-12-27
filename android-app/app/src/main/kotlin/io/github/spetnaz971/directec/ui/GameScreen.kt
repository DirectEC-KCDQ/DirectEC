// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Installed
import io.github.spetnaz971.directec.core.Resolved
import io.github.spetnaz971.directec.core.Usage
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.powerEffects
import io.github.spetnaz971.directec.data.powerModes
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull

@Composable
fun resolvedSettings(model: AppModel, game: Game, player: JsonObject = game.player): Resolved? {
    val asked = game.inspection to player
    val resolved by produceState(model.resolutions[asked], player, game.inspection) {
        value = try {
            model.resolve(game.copy(player = player)).also { model.resolutions[asked] = it }
        } catch (_: CoreException) {
            null
        }
    }
    return resolved
}

@Composable
fun GameScreen(model: AppModel, id: String, isWide: Boolean, play: (Game) -> Unit) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding)) {
        ScreenTitle(game.name, model::back)
        if (isWide) {
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Presentation(model, game, Modifier.width(200.dp))
                Column(Modifier.weight(1f), Arrangement.spacedBy(16.dp)) { Controls(model, game, play) }
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Controls(model, game, play)
                Presentation(model, game, Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun Presentation(model: AppModel, game: Game, modifier: Modifier) {
    var isChanging by remember { mutableStateOf(false) }
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.large
    Column(modifier, Arrangement.spacedBy(12.dp)) {
        Surface(
            { isChanging = true },
            Modifier.widthIn(max = 240.dp).fillMaxWidth().tip(Tip.Cover).focusFrame(source, shape)
                .semantics { contentDescription = tr("Changer la pochette") },
            shape = shape,
            interactionSource = source,
        ) {
            GameCover(model.covers, game, Modifier.fillMaxWidth().aspectRatio(COVER_RATIO))
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            val facts = listOfNotNull(
                apiName(game.api),
                if (game.is32Bit) tr("32 bits") else tr("64 bits"),
                tr("Joué {0}", readableDuration(game.playedSeconds)).takeIf { game.playedSeconds > 0 },
            )
            Text(facts.joinToString("  ·  "), style = MaterialTheme.typography.titleSmall)
            Help(game.executable)
        }
    }
    if (isChanging) CoverDialog(model, game) { isChanging = false }
}

@Composable
private fun Controls(model: AppModel, game: Game, play: (Game) -> Unit) {
    val resolved = resolvedSettings(model, game)

    antiCheatNotice(game)?.let { notice ->
        Panel(Modifier.fillMaxWidth(), tr("Multijoueur Avertissement")) {
            EmojiRow(Emoji.Blocked) { Text(notice) }
            Help(tr("Risque de bannissement : l'éditeur peut sanctionner un compte qui joue en ligne sur un système non prévu. DirectEC ne contourne aucun anti-triche."))
        }
    }
    if (resolved != null) MissingModules(model, game, resolved)
    if (game.isInstaller) InstalledPrograms(model, game)
    ActionButton(
        if (game.isInstaller) tr("Installer") else tr("Jouer"),
        { play(game) },
        Modifier.fillMaxWidth().heightIn(min = 72.dp).tip(Tip.Play),
        isMain = true,
        isStart = true,
        icon = R.drawable.ic_play,
    )
    Panel(Modifier.fillMaxWidth().tip(Tip.Power)) {
        Text(tr("Énergie"), style = MaterialTheme.typography.titleMedium)
        val power = resolved?.value("power_mode")?.contentOrNull
        Choice(powerModes, power, { model.change(game, mapOf("power_mode" to JsonPrimitive(it))) })
        powerEffects[power]?.let { Help(it) }
        ActionButton(tr("Moteur PC"), { model.open(Screen.Engine(game.id)) }, icon = R.drawable.ic_options)
    }
    resolved?.decisions?.filter { !it.byPlayer }?.map { it.reason }?.distinct()?.takeIf { it.isNotEmpty() }?.let {
        Panel(Modifier.fillMaxWidth(), tr("Choisi pour ce téléphone")) { Ruled(it) { reason -> Text(tr(reason), style = MaterialTheme.typography.bodyMedium) } }
    }
    if (game.isFromSteam) {
        if (resolved != null) SteamPanel(model, game, resolved)
        AchievementsPanel(model, game)
    }
    ShadersPanel(model, game)
    Management(model, game)
}

@Composable
private fun InstalledPrograms(model: AppModel, game: Game) {
    val scope = rememberCoroutineScope()
    var installed by remember(game.id) { mutableStateOf<Installed?>(null) }
    LifecycleResumeEffect(game.id) {
        val search = scope.launch { installed = model.installedBy(game) }
        onPauseOrDispose { search.cancel() }
    }
    val found = installed ?: return
    Panel(Modifier.fillMaxWidth(), tr("Programme installé")) {
        Help(tr("Choisis celui que « Jouer » lancera."))
        Ruled(found.executables) { executable ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(executable.path.substringAfterLast('/'), style = MaterialTheme.typography.titleMedium)
                    Help(executable.path.substringBeforeLast('/', ""))
                }
                ActionButton(tr("Choisir"), { model.useInstalled(game, found, executable) })
            }
        }
    }
}

@Composable
private fun SteamPanel(model: AppModel, game: Game, resolved: Resolved) {
    val games by model.steamAccount.games.collectAsStateWithLifecycle()
    val hasOwnMode = games.any { it.id == game.steamApp && it.safeMode != null }
    fun isOn(key: String) = resolved.value(key)?.booleanOrNull == true
    val isOffline = isOn("steam_offline")
    Panel(Modifier.fillMaxWidth()) {
        SteamLogo(28.dp, Modifier.padding(bottom = 6.dp))
        SwitchRow(
            tr("Démarrage en mode compatibilité"), isOn("steam_safe_mode"), { model.playSafely(game, it) },
            if (hasOwnMode) {
                tr("Prévu par le jeu, pour les appareils où il ne démarre pas.")
            } else {
                tr("Pour un jeu qui ne démarre pas : DirectEC prend ses réglages les plus sûrs.")
            },
        )
        Rule()
        SwitchRow(
            tr("Sauvegarde cloud"), isOn("steam_cloud") && !isOffline,
            { model.change(game, mapOf("steam_cloud" to JsonPrimitive(it))) },
            if (isOffline) tr("Indisponible hors ligne.") else tr("Steam synchronise tes parties avec tes autres appareils."),
            isEnabled = !isOffline,
        )
        Rule()
        SwitchRow(
            tr("Passer hors ligne"), isOffline, { model.change(game, mapOf("steam_offline" to JsonPrimitive(it))) },
            tr("Joue sans connexion, avec la session Steam de ce téléphone. Lance d'abord le jeu une fois en ligne."),
        )
    }
}

@Composable
private fun Management(model: AppModel, game: Game) {
    var isRenaming by remember { mutableStateOf(false) }
    var isRemoving by remember { mutableStateOf(false) }
    var refresh by remember { mutableIntStateOf(0) }
    val usage by produceState<Usage?>(null, game.id, refresh) {
        value = try {
            model.usage(game)
        } catch (_: CoreException) {
            null
        }
    }
    Panel(Modifier.fillMaxWidth(), tr("Gestion")) {
        usage?.let { Help(tr("Windows et sauvegardes : {0}  ·  Caches : {1}", readableSize(it.prefix), readableSize(it.cache))) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(tr("Renommer"), { isRenaming = true })
            ActionButton(tr("Vider les caches"), { model.clearCache(game).invokeOnCompletion { refresh++ } })
            ActionButton(tr("Sauvegardes"), { model.open(Screen.Saves(game.id)) })
            ActionButton("Direct Debug", { model.open(Screen.Log) })
            if (!game.isFromStore) ActionButton(tr("Retirer"), { isRemoving = true }, icon = R.drawable.ic_delete)
        }
    }
    if (isRenaming) {
        val name = rememberTextFieldState(game.name)
        Window(
            onDismissRequest = { isRenaming = false },
            title = { Text(tr("Renommer")) },
            text = { Field(name, label = tr("Nom du jeu")) },
            confirmButton = {
                ActionButton(tr("Enregistrer"), {
                    model.rename(game, name.content)
                    isRenaming = false
                }, isMain = true)
            },
            dismissButton = { ActionButton(tr("Annuler"), { isRenaming = false }) },
        )
    }
    if (isRemoving) {
        var keepsSaves by remember { mutableStateOf(true) }
        val files = if (game.isCopied || game.installer != null) tr("Les fichiers copiés dans DirectEC seront supprimés.") else tr("Le dossier du jeu ne sera pas touché.")
        Window(
            onDismissRequest = { isRemoving = false },
            title = { Text(tr("Retirer {0} ?", game.name)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(files)
                    SwitchRow(
                        tr("Garder une copie des sauvegardes"), keepsSaves, { keepsSaves = it },
                        tr("Elles seront restaurées si ce jeu est ajouté de nouveau."),
                    )
                }
            },
            confirmButton = { ActionButton(tr("Retirer"), { model.remove(game, keepsSaves) }, isMain = true) },
            dismissButton = { ActionButton(tr("Annuler"), { isRemoving = false }) },
        )
    }
}
