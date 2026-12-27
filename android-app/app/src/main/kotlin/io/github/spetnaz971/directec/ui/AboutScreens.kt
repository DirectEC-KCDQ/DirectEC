// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.BuildConfig
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.DirectX
import io.github.spetnaz971.directec.core.Hardware
import io.github.spetnaz971.directec.core.Probe
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.UpdateProblem
import io.github.spetnaz971.directec.data.UpdateState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

enum class LegalText(private val french: String, private val name_: String) {
    Terms("Contrat d'utilisation", "terms"),
    Privacy("Politique de confidentialité", "privacy"),
    ;

    val title: String get() = tr(french)
    val asset: String get() = "legal/$name_.${Texts.language.code}.txt"
}

@Composable
fun AboutScreen(model: AppModel) = LazyColumn(
    Modifier.fillMaxSize(),
    contentPadding = screenPadding,
    verticalArrangement = Arrangement.spacedBy(16.dp),
) {
    item { ScreenTitle(tr("À propos"), model::back) }
    item {
        Panel(Modifier.fillMaxWidth()) {
            Surface(shape = MaterialTheme.shapes.medium, color = Color.White) {
                Image(painterResource(R.drawable.logo), tr("Logo de DirectEC"), Modifier.padding(16.dp).height(120.dp))
            }
            Text("DirectEC ${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.titleMedium)
            Text("KCDQ© French Freeware", style = MaterialTheme.typography.bodyMedium)
            Help(tr("Aucun compte, aucune publicité, aucun pisteur."))
        }
    }
    item {
        Panel(Modifier.fillMaxWidth()) {
            LinkRow("Discord", tr("Entraide, nouveautés et idées pour DirectEC"), model::showDiscord)
            LinkRow(tr("Infos de l'appareil"), tr("Modèle, Android, pilote graphique, compatibilité DirectX"), { model.open(Screen.Device) })
            LinkRow(tr("Vérifier les mises à jour"), tr("Version installée : {0}", BuildConfig.VERSION_NAME), { model.open(Screen.Updates) })
            LinkRow(tr("Contrat d'utilisation"), tr("Conditions d'utilisation et garanties"), { model.open(Screen.Legal(LegalText.Terms)) })
            LinkRow(tr("Politique de confidentialité"), tr("Données conservées et envoyées"), { model.open(Screen.Legal(LegalText.Privacy)) })
            LinkRow(tr("Licences et mentions légales"), tr("Logiciels libres, polices, images, modules de Microsoft"), { model.open(Screen.ComponentLicences) })
        }
    }
}

fun describe(support: DirectX): String = when {
    !support.works && support.version == "12.2" -> tr("Incomplet : les jeux qui l'exigent ne démarreront pas")
    !support.works -> tr("Non compatible avec le pilote du système")
    support.version == "12" && support.missing.isNotEmpty() ->
        tr("Compatible, niveau {0}. Les jeux qui exigent le niveau 12_0 peuvent refuser de démarrer", level(support))
    else -> tr("Compatible, niveau {0}", level(support))
}

private fun level(support: DirectX) = support.level.ifEmpty { tr("inconnu") }

fun deviceReport(hardware: Hardware, probe: Probe): String = buildString {
    appendLine("DirectEC ${BuildConfig.VERSION_NAME}")
    for ((name, value) in deviceFacts(hardware, probe)) appendLine("$name : $value")
    for (support in probe.direct3d) {
        appendLine(tr("DirectX {0} : {1}", support.version, describe(support)))
        if (support.missing.isNotEmpty()) appendLine(tr("  Manque : {0}", support.missing.joinToString(", ")))
    }
}.trimEnd()

private fun deviceFacts(hardware: Hardware, probe: Probe): List<Pair<String, String>> = listOf(
    tr("Marque et modèle") to "${Build.MANUFACTURER.replaceFirstChar(Char::uppercase)} ${Build.MODEL}",
    tr("Système") to "Android ${Build.VERSION.RELEASE} (API ${hardware.androidApi})",
    tr("Processeur") to (chipName(hardware.soc)?.let { "$it (${hardware.soc})" } ?: hardware.soc),
    tr("Graphismes") to probe.gpu.ifEmpty { tr("aucun pilote Vulkan") },
    tr("Pilote") to probe.driver.ifEmpty { tr("inconnu") },
    "Vulkan" to probe.vulkan.ifEmpty { "absent" },
    tr("Mémoire") to readableSize(hardware.ramMb.toLong() shl 20),
    tr("Écran") to "${hardware.displayWidth} × ${hardware.displayHeight}, ${hardware.refreshHz.toInt()} Hz${if (hardware.hdr) ", HDR" else ""}",
)

@Composable
fun DeviceScreen(model: AppModel) {
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val probe by produceState<Probe?>(null) { value = model.probe() }
    val report = hardware?.let { known -> probe?.let { deviceReport(known, it) } }
    val export = rememberLauncherForActivityResult(CreateDocument("text/plain")) { target ->
        if (target != null && report != null) model.export(report, target)
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item {
            ScreenTitle(tr("Infos de l'appareil"), model::back) {
                ActionButton(tr("Exporter"), { export.launch("directec-appareil.txt") }, isEnabled = report != null)
            }
        }
        val (known, found) = (hardware ?: return@LazyColumn) to (probe ?: return@LazyColumn)
        item {
            Panel(Modifier.fillMaxWidth(), tr("Ce téléphone")) {
                for ((name, value) in deviceFacts(known, found)) FactRow(name, value)
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Compatibilité DirectX")) {
                for (support in found.direct3d) DirectXRow(support)
                Help(tr("Évalué avec le pilote du système, selon les critères de DXVK et de VKD3D-Proton. Le résultat peut varier avec un autre pilote."))
            }
        }
    }
}

@Composable
private fun DirectXRow(support: DirectX) = Row(
    Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) {
        Text("DirectX ${support.version}", style = MaterialTheme.typography.titleMedium)
        Text(describe(support))
        if (support.missing.isNotEmpty()) Help(tr("Manque au pilote : {0}", support.missing.joinToString(", ")))
    }
    Badge(if (support.works) tr("Oui") else tr("Non"), isWarning = !support.works)
}

@Composable
fun UpdatesScreen(model: AppModel) {
    val state by model.updates.state.collectAsStateWithLifecycle()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Mises à jour"), model::back) }
        item {
            Panel(Modifier.fillMaxWidth(), "DirectEC ${BuildConfig.VERSION_NAME}") {
                when (val current = state) {
                    UpdateState.Unknown -> Text(tr("Cherche une version plus récente sur la page GitHub de DirectEC."))
                    UpdateState.Searching -> Text(tr("Recherche…"))
                    UpdateState.Current -> Text(tr("Tu as la dernière version."))
                    is UpdateState.Available, is UpdateState.Ready -> UpdateOffer(model, current)
                    is UpdateState.Downloading -> {
                        Text(tr("Téléchargement : {0} sur {1}", readableSize(current.bytes), readableSize(current.total)))
                        Bar(current.bytes.toFloat() / current.total.coerceAtLeast(1))
                    }
                    UpdateState.Installing -> Text(tr("Confirme l'installation dans Android. DirectEC se fermera ensuite."))
                    is UpdateState.Failed -> Text(explain(current.problem), color = MaterialTheme.colorScheme.error)
                }
                val isBusy = state is UpdateState.Searching || state is UpdateState.Downloading || state is UpdateState.Installing
                if (!isBusy) ActionButton(tr("Vérifier maintenant"), model::searchUpdate)
                Help(tr("Jeux, sauvegardes et composants sont conservés."))
            }
        }
        item {
            val options by model.preferences.options.collectAsStateWithLifecycle()
            Panel(Modifier.fillMaxWidth()) {
                SwitchRow(
                    tr("Mises à jour automatiques"), options.staysCurrent,
                    { isOn -> model.preferences.change { it.copy(staysCurrent = isOn) } },
                    tr("Recherche à l'ouverture, téléchargement en Wi-Fi. Tu choisis quand installer."),
                )
            }
        }
    }
}

@Composable
fun UpdateOffer(model: AppModel, state: UpdateState) {
    if (state is UpdateState.Available) {
        Text(tr("La version {0} est disponible ({1}).", state.update.version, readableSize(state.update.bytes)))
        ActionButton(tr("Télécharger et installer"), { model.update(state.update) }, isMain = true)
    }
    if (state is UpdateState.Ready) {
        Text(tr("La version {0} est prête.", state.update.version))
        ActionButton(tr("Installer"), { model.installUpdate(state.update) }, isMain = true)
    }
}

private fun explain(problem: UpdateProblem): String = when (problem) {
    UpdateProblem.Unreachable -> tr("Serveur de mises à jour injoignable. Vérifie le réseau, puis réessaie.")
    UpdateProblem.Incomplete -> tr("Fichier incomplet ou modifié : son empreinte ne correspond pas. Rien n'a été installé.")
    UpdateProblem.NotOurs -> tr("Signature différente de la version installée. Rien n'a été installé.")
    UpdateProblem.Refused -> tr("Échec de la mise à jour. Autorise DirectEC à installer des applications, puis réessaie.")
}

@Composable
fun LegalScreen(model: AppModel, text: LegalText) {
    val assets = LocalContext.current.assets
    val lines by produceState(emptyList<String>(), text.asset) {
        value = withContext(Dispatchers.IO) { assets.open(text.asset).bufferedReader().use { it.readLines() } }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item { ScreenTitle(text.title, model::back) }
        items(lines.filter(String::isNotBlank)) {
            if (it.startsWith("# ")) {
                Text(
                    it.removePrefix("# "), Modifier.padding(top = 12.dp),
                    color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleMedium,
                )
            } else {
                Text(it)
            }
        }
    }
}
