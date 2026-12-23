// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.AppliedTreatment
import io.github.spetnaz971.directec.core.Cause
import io.github.spetnaz971.directec.core.Treatment
import io.github.spetnaz971.directec.core.WindowsModule
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.core.trCore
import io.github.spetnaz971.directec.data.CatalogEntry
import io.github.spetnaz971.directec.data.DoctorState
import io.github.spetnaz971.directec.data.DoctorWork
import io.github.spetnaz971.directec.data.Game

/** The most recent ones: a game is examined after it was played. */
private const val SHOWN_GAMES = 8

/** After the title and the questions. */
private const val FIRST_RESULT = 2

/** Of the word "Doctor" in the picture of the doctor. Readable on both backgrounds. */
private val DoctorBlue = Color(0xFF037FE3)

/** What the player may see, by the names of the core. */
private val symptoms get() = listOf(
    null to tr("Je ne sais pas"),
    "crash" to tr("Il plante"),
    "no-start" to tr("Il ne démarre pas"),
    "black-screen" to tr("Écran noir"),
    "slow" to tr("Lent ou saccadé"),
    "graphics" to tr("Image abîmée"),
    "no-sound" to tr("Pas de son"),
    "videos" to tr("Vidéos illisibles"),
)

private fun originName(origin: String): String = when (origin) {
    "directec" -> "DirectEC"
    "wine" -> "Wine"
    "dxvk" -> "DXVK"
    "vkd3d" -> "VKD3D-Proton"
    "translator" -> tr("Traducteur CPU")
    "driver" -> tr("Pilote graphique")
    "game" -> tr("Le jeu")
    "phone" -> tr("Le téléphone")
    else -> tr("Origine inconnue")
}

private fun certaintyOf(cause: Cause): String = when (cause.certainty) {
    "sure" -> tr("Constaté pendant la dernière partie")
    "likely" -> tr("Très probable")
    else -> tr("Possible")
}

/** Finds why a game fails, and repairs it. Nothing starts by itself, and never during a game. */
@Composable
fun DoctorScreen(model: AppModel) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val state by model.doctor.state.collectAsStateWithLifecycle()
    val modules by produceState(emptyList<WindowsModule>()) { value = model.modules() }
    var chosen by rememberSaveable { mutableStateOf(state.gameId) }
    var symptom by rememberSaveable { mutableStateOf(state.symptom) }
    // One of them may have been removed.
    val game = games.find { it.id == chosen } ?: games.firstOrNull()
    val place = rememberLazyListState()
    // In landscape, what was found is below the screen.
    LaunchedEffect(state.consultation) { if (state.consultation != null) place.animateScrollToItem(FIRST_RESULT) }
    LazyColumn(Modifier.fillMaxSize(), place, screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { Header() }
        if (game == null) {
            item {
                Panel(Modifier.fillMaxWidth(), tr("Aucun patient")) {
                    Text(tr("Ajoute un jeu et lance-le : s'il se passe mal, reviens ici."))
                }
            }
            return@LazyColumn
        }
        item {
            Panel(Modifier.fillMaxWidth().tip(Tip.Doctor), tr("Quel jeu ?")) {
                Choice(games.take(SHOWN_GAMES).map { it.id to it.name }, game.id, { chosen = it })
                Text(tr("Que se passe-t-il ?"), style = MaterialTheme.typography.titleMedium)
                Choice(symptoms, symptom, { symptom = it })
                ActionButton(
                    workName(state.work) ?: tr("Examiner"), { model.examine(game, symptom) },
                    Modifier.fillMaxWidth(), isMain = true, isEnabled = state.work == null,
                )
            }
        }
        val found = state.consultation?.takeIf { state.gameId == game.id } ?: return@LazyColumn
        if (found.treatments.isNotEmpty()) {
            item {
                Panel(Modifier.fillMaxWidth(), tr("Corrections en place")) {
                    for (treatment in found.treatments) AppliedRow(model, game, treatment, state, modules)
                }
            }
        }
        if (found.causes.isEmpty()) item { NothingWrong(found.hasLog) }
        items(found.causes, key = { "${game.id}/${it.id}" }) { CausePanel(model, game, it, state, modules) }
    }
}

private fun workName(work: DoctorWork?): String? = when (work) {
    DoctorWork.Examining -> tr("Examen en cours…")
    DoctorWork.Installing -> tr("Installation en cours…")
    DoctorWork.Treating -> tr("Correction en cours…")
    null -> null
}

@Composable
private fun Header() = Row(
    Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 4.dp),
    Arrangement.spacedBy(16.dp),
    Alignment.CenterVertically,
) {
    Image(painterResource(R.drawable.ic_doctor), null, Modifier.size(72.dp))
    Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
        val name = buildAnnotatedString {
            append("Direct'")
            withStyle(SpanStyle(DoctorBlue)) { append("Doctor") }
        }
        Text(name, style = MaterialTheme.typography.headlineMedium)
        Help(tr("Trouve pourquoi un jeu plante, puis le corrige. Sans Internet, et jamais pendant une partie."))
    }
}

@Composable
private fun NothingWrong(hasLog: Boolean) = Panel(Modifier.fillMaxWidth(), if (hasLog) tr("Rien d'anormal") else tr("Pas encore de journal")) {
    Text(
        if (hasLog) {
            tr("La dernière partie s'est bien passée. Si quelque chose te gêne quand même, dis ce que tu vois, puis examine à nouveau.")
        } else {
            tr("Le docteur lit le journal de la dernière partie, et ce n'était pas ce jeu. Lance-le, puis reviens, ou dis ce que tu vois.")
        },
    )
}

@Composable
private fun CausePanel(model: AppModel, game: Game, cause: Cause, state: DoctorState, modules: List<WindowsModule>) {
    val catalog by model.setup.catalog.collectAsStateWithLifecycle()
    val states by model.setup.states.collectAsStateWithLifecycle()
    var asked by remember { mutableStateOf<Treatment?>(null) }
    // Those that touch the files of the game ask first.
    val treat = { treatment: Treatment ->
        if (treatment.files.isEmpty()) model.treat(game, cause, treatment) else asked = treatment
    }
    Panel(Modifier.fillMaxWidth(), trCore(cause.title)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Badge(originName(cause.origin), isWarning = cause.severity == "fatal" && cause.certainty == "sure")
            Badge(certaintyOf(cause))
        }
        Text(tr(cause.advice))
        for (line in cause.evidence) {
            Text(line, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        when (cause.opens) {
            "storage" -> ActionButton(tr("Voir le stockage"), { model.open(Screen.Storage) })
            "components" -> ActionButton(tr("Voir les composants"), { model.open(Screen.Main(Tab.Components)) })
        }
        for ((index, treatment) in cause.treatments.withIndex()) {
            val needed = model.doctor.needs(game, treatment, modules)
            if (index == 1) Text(tr("Sinon, dans l'ordre"), style = MaterialTheme.typography.titleMedium)
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(nameOf(treatment.key, treatment.label, treatment.files, catalog.components, modules))
                    if (needed.isNotEmpty()) Help(tr("À télécharger : {0}", readableSize(needed.sumOf { it.bytes })))
                    if (treatment.hasWorked) Help(tr("A déjà marché sur ce téléphone"))
                }
                ActionButton(if (index == 0) tr("Corriger") else tr("Essayer"), { treat(treatment) }, isMain = index == 0, isEnabled = state.work == null)
            }
            for (entry in needed) states[entry.id]?.let { InstallProgress(entry.name, it) }
        }
    }
    asked?.let { treatment ->
        AlertDialog(
            onDismissRequest = { asked = null },
            title = { Text(tr("Garde une copie de tes parties")) },
            text = {
                Text(tr("Cette correction met de côté : {0}. DirectEC copie d'abord les sauvegardes qu'il trouve, mais garde aussi la tienne. Tout peut être remis en place d'un geste.", treatment.files.joinToString(", ")))
            },
            confirmButton = {
                ActionButton(tr("Copier et corriger"), {
                    asked = null
                    model.treat(game, cause, treatment)
                }, isMain = true)
            },
            dismissButton = { ActionButton(tr("Annuler"), { asked = null }) },
        )
    }
}

/** A treatment, in the words of the player. [key] is `kind=version` or `module=name`. */
private fun nameOf(key: String, label: String, files: List<String>, catalog: List<CatalogEntry>, modules: List<WindowsModule>): String {
    val value = key.substringAfter('=')
    return when {
        files.isNotEmpty() -> tr("Mettre de côté : {0}", files.joinToString(", "))
        label.isNotEmpty() -> tr(label)
        value == "system" -> tr("Pilote du téléphone")
        key.startsWith("module=") -> tr("Installer {0}", modules.find { it.id == value }?.let { tr(it.name) } ?: value)
        else -> tr("Passer à {0}", catalog.find { it.id == value }?.let { tr(it.name) } ?: value)
    }
}

@Composable
private fun AppliedRow(model: AppModel, game: Game, treatment: AppliedTreatment, state: DoctorState, modules: List<WindowsModule>) {
    val catalog by model.setup.catalog.collectAsStateWithLifecycle()
    val isIdle = state.work == null
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Text(nameOf(treatment.treatment, treatment.label, treatment.files, catalog.components, modules), style = MaterialTheme.typography.titleMedium)
        Help(
            when {
                treatment.hasWorked == true -> tr("{0} : réglé.", trCore(treatment.title))
                treatment.hasWorked == false -> tr("{0} : toujours là. La prochaine correction remplacera celle-ci.", trCore(treatment.title))
                treatment.isTried -> tr("{0} : est-ce réglé ?", trCore(treatment.title))
                else -> tr("{0} : relance le jeu, puis reviens ici.", trCore(treatment.title))
            },
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (treatment.isTried && treatment.hasWorked == null) {
                ActionButton(tr("Oui, réglé"), { model.conclude(game, treatment, true) }, isMain = true, isEnabled = isIdle)
                ActionButton(tr("Non, toujours pareil"), { model.conclude(game, treatment, false) }, isEnabled = isIdle)
            }
            ActionButton(tr("Tout remettre comme avant"), { model.undo(game, treatment) }, isEnabled = isIdle)
        }
    }
}
