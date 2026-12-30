// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import io.github.spetnaz971.directec.data.readableVersion

private const val FIRST_RESULT = 2

private val DoctorBlue = Color(0xFF037FE3)

private val symptoms get() = listOf(
    null to tr("Détection automatique"),
    "crash" to tr("Plantage"),
    "no-start" to tr("Démarrage impossible"),
    "black-screen" to tr("Écran noir"),
    "slow" to tr("Lenteurs"),
    "graphics" to tr("Défauts graphiques"),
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
    "sure" -> tr("Constaté")
    "likely" -> tr("Cause probable")
    else -> tr("Cause possible")
}

@Composable
fun DoctorScreen(model: AppModel) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val state by model.doctor.state.collectAsStateWithLifecycle()
    val modules by produceState(emptyList<WindowsModule>()) { value = model.modules() }
    var chosen by rememberSaveable { mutableStateOf(state.gameId) }
    var symptom by rememberSaveable { mutableStateOf(state.symptom) }
    val game = games.find { it.id == chosen } ?: games.firstOrNull()
    val found = state.consultation?.takeIf { game != null && state.gameId == game.id && state.symptom == symptom }
    val idle = state.work == null
    var history by rememberSaveable(game?.id, symptom) { mutableStateOf(false) }
    val applied = found?.treatments?.map { it.id }?.toSet()
    var previousIds by remember(game?.id, symptom) { mutableStateOf(applied) }
    LaunchedEffect(applied) {
        val before = previousIds
        if (before != null && applied != null && applied.any { it !in before }) history = true
        previousIds = applied
    }
    val place = rememberLazyListState()
    LaunchedEffect(state.consultation) {
        if (found != null) place.animateScrollToItem(FIRST_RESULT)
    }
    LazyColumn(Modifier.fillMaxSize(), place, screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { Header() }
        if (game == null) {
            item {
                Panel(Modifier.fillMaxWidth(), tr("Aucun jeu")) {
                    Text(tr("Ajoute un jeu pour lancer un diagnostic."))
                }
            }
            return@LazyColumn
        }
        item {
            Panel(Modifier.fillMaxWidth().tip(Tip.Doctor), tr("Jeu à analyser")) {
                Choice(games.map { it.id to it.name }, game.id, { chosen = it }, isEnabled = { idle })
                Text(tr("Problème rencontré"), style = MaterialTheme.typography.titleMedium)
                Choice(symptoms, symptom, { symptom = it }, isEnabled = { idle })
                ActionButton(
                    workName(state.work) ?: tr("Analyser"), {
                        history = false
                        model.examine(game, symptom)
                    },
                    Modifier.fillMaxWidth(), isMain = true, isEnabled = idle,
                )
            }
        }
        if (found == null) return@LazyColumn
        val hasHistory = found.treatments.isNotEmpty()
        item {
            Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(game.name, style = MaterialTheme.typography.titleLarge)
                    Badge(symptoms.firstOrNull { it.first == symptom }?.second ?: tr("Détection automatique"), isSoft = true)
                }
                if (hasHistory) {
                    Choice(
                        listOf(false to tr("Diagnostic"), true to tr("Corrections appliquées")),
                        history, { history = it }, isEnabled = { idle }, fills = true,
                    )
                }
            }
        }
        if (history && hasHistory) {
            items(found.treatments, key = { it.id }) { treatment ->
                Panel(Modifier.fillMaxWidth()) { AppliedRow(model, game, treatment, state, modules) }
            }
        } else {
            if (found.causes.isEmpty()) item { NothingWrong(found.hasLog) }
            items(found.causes, key = { game.id + "/" + symptom + "/" + it.id }) { cause ->
                CausePanel(model, game, cause, state, modules)
            }
        }
    }
}

private fun workName(work: DoctorWork?): String? = when (work) {
    DoctorWork.Examining -> tr("Analyse en cours…")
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
        Help(tr("Diagnostic et réparation des jeux."))
    }
}

@Composable
private fun NothingWrong(hasLog: Boolean) = Panel(Modifier.fillMaxWidth(), if (hasLog) tr("Aucun problème détecté") else tr("Aucun journal disponible")) {
    Text(
        if (hasLog) {
            tr("La dernière partie s'est terminée normalement. Si un problème persiste, sélectionne-le, puis relance l'analyse.")
        } else {
            tr("Seule la dernière partie peut être analysée. Lance ce jeu ou sélectionne le problème rencontré.")
        },
    )
}

@Composable
private fun CausePanel(
    model: AppModel,
    game: Game,
    cause: Cause,
    state: DoctorState,
    modules: List<WindowsModule>,
) {
    val catalog by model.setup.catalog.collectAsStateWithLifecycle()
    val states by model.setup.states.collectAsStateWithLifecycle()
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    var asked by remember(cause) { mutableStateOf<Treatment?>(null) }
    var details by rememberSaveable(cause.id) { mutableStateOf(false) }
    val certain = cause.certainty == "sure"
    val idle = state.work == null
    val apply: (Treatment) -> Unit = { treatment ->
        if (idle) model.treat(game, cause, treatment)
    }
    Panel(Modifier.fillMaxWidth()) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Badge(certaintyOf(cause), isWarning = certain && cause.severity == "fatal")
            Badge(originName(cause.origin), isSoft = true)
        }
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(trCore(cause.title), style = MaterialTheme.typography.titleLarge)
            Text(tr(cause.advice), color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        when (cause.opens) {
            "storage" -> ActionButton(tr("Voir le stockage"), { model.open(Screen.Storage) })
            "add-game" -> ActionButton(tr("Ajouter le jeu à nouveau"), model::startImport)
            "components" -> ActionButton(tr("Voir les composants"), { model.open(Screen.Main(Tab.Components)) })
        }
        for ((index, treatment) in cause.treatments.withIndex()) {
            val needed = remember(game, treatment, modules, catalog, installed) { model.doctor.needs(game, treatment, modules) }
            val previous = state.consultation?.treatments?.firstOrNull {
                it.treatment == treatment.key && it.files == treatment.files && it.title == cause.title
            }
            if (index == 1) Text(tr("Autres solutions"), style = MaterialTheme.typography.titleMedium)
            val label = nameOf(treatment.key, treatment.label, treatment.files, catalog.components, modules)
            val action = when {
                !certain -> tr("Essayer")
                index == 0 -> tr("Corriger")
                else -> tr("Appliquer")
            }
            TreatmentRow(label, action, certain && index == 0, idle, {
                if (certain && treatment.files.isEmpty()) apply(treatment) else asked = treatment
            }) {
                if (needed.isNotEmpty()) Help(tr("À télécharger : {0}", readableSize(needed.sumOf { it.bytes })))
                when {
                    previous?.hasWorked == false -> Help(tr("Essai non concluant"))
                    previous?.isTried == true && previous.hasWorked == null -> Help(tr("Déjà essayé"))
                    treatment.hasWorked -> Help(tr("Déjà efficace sur ce téléphone"))
                }
            }
            for (entry in needed) states[entry.id]?.let { InstallProgress(entry.name, it) }
        }
        if (cause.evidence.isNotEmpty()) {
            TextButton(onClick = { details = !details }) {
                Text(if (details) tr("Masquer le journal") else tr("Extraits du journal"))
            }
            if (details) for (line in cause.evidence.distinct()) {
                Text(line, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
    asked?.let { treatment ->
        val files = treatment.files.isNotEmpty()
        Window(
            onDismissRequest = { asked = null },
            title = { Text(if (files) tr("Sauvegarde recommandée") else tr("Essayer cette solution ?")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(game.name, style = MaterialTheme.typography.titleMedium)
                    if (files) {
                        Text(tr("Fichiers du jeu désactivés : {0}. DirectEC copie d'abord les sauvegardes détectées ; conserve aussi ta propre copie. Modification réversible.", treatment.files.joinToString(", ")))
                    } else {
                        Text(trCore(cause.title))
                        Text(nameOf(treatment.key, treatment.label, treatment.files, catalog.components, modules))
                    }
                }
            },
            confirmButton = {
                ActionButton(if (files) tr("Continuer") else tr("Appliquer"), {
                    asked = null
                    apply(treatment)
                }, isMain = true, isEnabled = idle)
            },
            dismissButton = { ActionButton(tr("Annuler"), { asked = null }) },
        )
    }
}

@Composable
private fun TreatmentRow(
    label: String,
    action: String,
    primary: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    detail: @Composable () -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val description: @Composable () -> Unit = {
            Text(label, style = MaterialTheme.typography.titleMedium)
            detail()
        }
        if (maxWidth < 380.dp) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                description()
                ActionButton(action, onClick, Modifier.fillMaxWidth(), isMain = primary, isEnabled = enabled)
            }
        } else {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { description() }
                ActionButton(action, onClick, isMain = primary, isEnabled = enabled)
            }
        }
    }
}

private fun nameOf(key: String, label: String, files: List<String>, catalog: List<CatalogEntry>, modules: List<WindowsModule>): String {
    val value = key.substringAfter('=')
    return when {
        files.isNotEmpty() -> tr("Désactiver : {0}", files.joinToString(", "))
        label.isNotEmpty() -> tr(label)
        value == "system" -> tr("Pilote du téléphone")
        key.startsWith("module=") -> tr("Installer {0}", modules.find { it.id == value }?.let { tr(it.name) } ?: value)
        else -> tr("Passer à {0}", catalog.find { it.id == value }?.let { tr(it.name) } ?: readableVersion(key.substringBefore('=').replace('_', '-'), value))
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
                treatment.hasWorked == true -> tr("{0} : résolu.", trCore(treatment.title))
                treatment.hasWorked == false -> tr("{0} : non résolu. Essaie une autre solution.", trCore(treatment.title))
                treatment.isTried -> tr("{0} : problème résolu ?", trCore(treatment.title))
                else -> tr("{0} : relance le jeu pour vérifier.", trCore(treatment.title))
            },
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (treatment.isTried && treatment.hasWorked == null) {
                ActionButton(tr("Résolu"), { model.conclude(game, treatment, true) }, isMain = true, isEnabled = isIdle)
                ActionButton(tr("Non résolu"), { model.conclude(game, treatment, false) }, isEnabled = isIdle)
            }
            ActionButton(tr("Annuler la correction"), { model.undo(game, treatment) }, isEnabled = isIdle)
        }
    }
}
