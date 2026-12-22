// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.ShaderStatus
import io.github.spetnaz971.directec.core.ShaderSummary
import io.github.spetnaz971.directec.data.Game
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

/** Where the files are given to the shared library. */
private const val SHARING = "https://github.com/DirectEC-KCDQ/DirectEC/issues/new?template=dsd.yml&title="

@Composable
private fun shadersOf(model: AppModel, game: Game, refresh: Int): ShaderStatus? {
    val status by produceState<ShaderStatus?>(null, game.player, game.playedSeconds, refresh) {
        value = try {
            model.shaders(game)
        } catch (_: CoreException) {
            ShaderStatus()
        }
    }
    return status
}

/** "120 shaders prêts sur 150". */
internal fun describe(summary: ShaderSummary): String {
    val known = summary.recorded + summary.shared
    return when {
        known == 0 -> "Aucun shader connu pour l'instant. DirectEC les retient pendant la première partie."
        summary.compiled + summary.refused >= known -> "${counted(summary.compiled, "shader")} prêts : rien à compiler au prochain lancement."
        else -> "${grouped(summary.compiled)} prêts sur ${counted(known, "shader")}. Le reste sera préparé au prochain lancement."
    }
}

/** On the page of a game: the state in one line, and the question asked once. */
@Composable
fun ShadersPanel(model: AppModel, game: Game) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    var refresh by remember { mutableIntStateOf(0) }
    val status = shadersOf(model, game, refresh)
    LaunchedEffect(game.id, options.receivesShaders) {
        model.refreshShaders(game).join()
        refresh++
    }
    Panel(Modifier.fillMaxWidth(), "Direct Shader Delivery") {
        status?.let { Text(describe(it.total)) }
        if (options.receivesShaders == null) {
            Text("Recevoir aussi les shaders rencontrés par les autres joueurs ? Moins de saccades dès la première partie.")
            Help("Demandés à GitHub en Wi-Fi, une fois par jour et par jeu, sans compte.")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton("Les recevoir", { model.receiveShaders(true) })
                ActionButton("Non merci", { model.receiveShaders(false) })
            }
        }
        ActionButton("Gérer les shaders", { model.open(Screen.Shaders(game.id)) })
    }
}

/** What is known of the shaders of a game, and how to exchange them. */
@Composable
fun ShadersScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    var refresh by remember { mutableIntStateOf(0) }
    var isDeleting by remember { mutableStateOf(false) }
    val status = shadersOf(model, game, refresh)
    val isDelivered = resolvedSettings(model, game)?.value("shader_delivery")?.booleanOrNull
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding),
        Arrangement.spacedBy(16.dp),
    ) {
        ScreenTitle("Shaders", model::back)
        Panel(Modifier.fillMaxWidth(), game.name) {
            Text("Un jeu PC fabrique ses shaders en pleine partie, et chacun peut causer une saccade. DirectEC les retient, puis les prépare avant de lancer le jeu.")
            status?.let { State(it.total) }
            isDelivered?.let { isOn ->
                SwitchRow(
                    "Préparer avant de jouer", isOn,
                    { model.change(game, mapOf("shader_delivery" to JsonPrimitive(it))) },
                    "Le jeu peut toujours être lancé sans attendre, avec « Passer ».",
                )
            }
        }
        Receiving(model, game) { refresh++ }
        Sharing(model, game, isPossible = (status?.total?.let { it.recorded + it.compiled } ?: 0) > 0)
        if (status != null && status.total.bytes > 0) {
            Panel(Modifier.fillMaxWidth(), "Repartir de zéro") {
                Text("Utile si l'image est corrompue après une mise à jour.")
                ActionButton("Supprimer les shaders", { isDeleting = true })
            }
        }
    }
    if (isDeleting) {
        AlertDialog(
            onDismissRequest = { isDeleting = false },
            title = { Text("Supprimer les shaders ?") },
            text = { Text("Les saccades reviendront le temps que DirectEC les apprenne à nouveau. Tes sauvegardes ne sont pas touchées.") },
            confirmButton = {
                ActionButton("Supprimer", {
                    isDeleting = false
                    model.deleteShaders(game).invokeOnCompletion { refresh++ }
                }, isMain = true)
            },
            dismissButton = { ActionButton("Annuler", { isDeleting = false }) },
        )
    }
}

@Composable
private fun State(summary: ShaderSummary) {
    val known = summary.recorded + summary.shared
    Text(describe(summary), style = MaterialTheme.typography.titleMedium)
    if (known == 0) return
    LinearProgressIndicator({ summary.compiled / known.toFloat() }, Modifier.fillMaxWidth())
    val refused = if (summary.refused > 0) "  ·  ${grouped(summary.refused)} refusés par le pilote" else ""
    Help("Tes parties : ${grouped(summary.recorded)}  ·  Autres joueurs : ${grouped(summary.shared)}$refused  ·  ${readableSize(summary.bytes)}")
}

@Composable
private fun Receiving(model: AppModel, game: Game, onChange: () -> Unit) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val progress by model.shaderLibrary.progress.collectAsStateWithLifecycle()
    var isAsking by remember { mutableStateOf(false) }
    var answer by remember { mutableStateOf<String?>(null) }
    Panel(Modifier.fillMaxWidth(), "Recevoir") {
        Text("Les shaders rencontrés par les joueurs qui ont le même jeu. Ils sont signés par DirectEC, puis compilés par ton propre pilote.")
        SwitchRow(
            "Automatiquement", options.receivesShaders == true, { model.receiveShaders(it) },
            "En Wi-Fi, une fois par jour et par jeu.",
        )
        ActionButton("Chercher maintenant", {
            isAsking = true
            answer = null
            model.downloadShaders(game) { answer = it }.invokeOnCompletion {
                isAsking = false
                onChange()
            }
        }, isEnabled = !isAsking)
        progress?.takeIf { it.total > 0 }?.let {
            LinearProgressIndicator({ it.bytes / it.total.toFloat() }, Modifier.fillMaxWidth())
            Help("${readableSize(it.bytes)} sur ${readableSize(it.total)}")
        }
        answer?.let { Help(it) }
    }
}

@Composable
private fun Sharing(model: AppModel, game: Game, isPossible: Boolean) {
    val links = LocalUriHandler.current
    // Kept while the player chooses where to write the file.
    var isSending by rememberSaveable { mutableStateOf(false) }
    var isExplaining by remember { mutableStateOf(false) }
    var answer by remember { mutableStateOf<String?>(null) }
    val export = rememberLauncherForActivityResult(CreateDocument("application/zip")) { target ->
        if (target != null) {
            model.exportShaders(game, target) {
                answer = "${counted(it.pipelines, "shader")} dans le fichier, ${readableSize(it.bytes)}."
                if (isSending) links.openUri(SHARING + Uri.encode("[DSD] ${game.name}"))
            }
        }
    }
    val write = { sends: Boolean ->
        isSending = sends
        export.launch("${game.name}.directec-shaders.zip")
    }
    Panel(Modifier.fillMaxWidth(), "Partager") {
        Text("Tes shaders épargnent des saccades aux autres. Un shader n'est publié que lorsque trois joueurs différents ont envoyé exactement le même.")
        Help("Le fichier contient les shaders, le nom du jeu, le modèle du processeur graphique, son pilote et la version d'Android. Rien d'autre.")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton("Envoyer à la bibliothèque", { isExplaining = true }, isMain = true, isEnabled = isPossible)
            ActionButton("Exporter en .zip", { write(false) }, isEnabled = isPossible)
        }
        if (!isPossible) Help("Joue d'abord une partie.")
        answer?.let { Help(it) }
    }
    if (isExplaining) {
        AlertDialog(
            onDismissRequest = { isExplaining = false },
            title = { Text("Envoyer en deux étapes") },
            text = {
                Text("1. Choisis où enregistrer le fichier .zip.\n2. La page GitHub de DirectEC s'ouvre : ajoute le fichier, puis valide.\n\nIl faut un compte GitHub, et ton envoi y sera public.")
            },
            confirmButton = {
                ActionButton("Continuer", {
                    isExplaining = false
                    write(true)
                }, isMain = true)
            },
            dismissButton = { ActionButton("Annuler", { isExplaining = false }) },
        )
    }
}
