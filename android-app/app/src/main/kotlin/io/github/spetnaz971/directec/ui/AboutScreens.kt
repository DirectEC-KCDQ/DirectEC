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
import io.github.spetnaz971.directec.data.UpdateProblem
import io.github.spetnaz971.directec.data.UpdateState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

enum class LegalText(val title: String, val asset: String) {
    Terms("Contrat d'utilisation", "legal/terms.txt"),
    Privacy("Politique de confidentialité", "legal/privacy.txt"),
}

@Composable
fun AboutScreen(model: AppModel) = LazyColumn(
    Modifier.fillMaxSize(),
    contentPadding = screenPadding,
    verticalArrangement = Arrangement.spacedBy(16.dp),
) {
    item { ScreenTitle("À propos", model::back) }
    item {
        Panel(Modifier.fillMaxWidth()) {
            // On white: a part of its name is dark.
            Surface(shape = MaterialTheme.shapes.medium, color = Color.White) {
                Image(painterResource(R.drawable.logo), "Logo de DirectEC", Modifier.padding(16.dp).height(120.dp))
            }
            Text("DirectEC ${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.titleMedium)
            Help("Aucun compte, aucune publicité, aucun pisteur.")
        }
    }
    item {
        Panel(Modifier.fillMaxWidth()) {
            LinkRow("Infos de l'appareil", "Modèle, Android, pilote graphique, compatibilité DirectX", { model.open(Screen.Device) })
            LinkRow("Vérifier les mises à jour", "Version installée : ${BuildConfig.VERSION_NAME}", { model.open(Screen.Updates) })
            LinkRow("Contrat d'utilisation", "Ce que DirectEC permet, et ce qu'il ne garantit pas", { model.open(Screen.Legal(LegalText.Terms)) })
            LinkRow("Politique de confidentialité", "Ce qui sort du téléphone, et ce qui y reste", { model.open(Screen.Legal(LegalText.Privacy)) })
            LinkRow("Licences et mentions légales", "Logiciels libres, polices, images, modules de Microsoft", { model.open(Screen.ComponentLicences) })
        }
    }
}

/** What DirectX does on this phone, in a sentence. */
fun describe(support: DirectX): String = when {
    !support.works && support.version == "12.2" -> "Incomplet : les jeux qui l'exigent ne démarreront pas"
    !support.works -> "Non compatible avec le pilote du système"
    support.version == "12" && support.missing.isNotEmpty() ->
        "Compatible, niveau ${level(support)}. Les jeux qui exigent le niveau 12_0 peuvent refuser de démarrer"
    else -> "Compatible, niveau ${level(support)}"
}

private fun level(support: DirectX) = support.level.ifEmpty { "inconnu" }

/** The same facts as on the screen, to be kept or sent. */
fun deviceReport(hardware: Hardware, probe: Probe): String = buildString {
    appendLine("DirectEC ${BuildConfig.VERSION_NAME}")
    for ((name, value) in deviceFacts(hardware, probe)) appendLine("$name : $value")
    for (support in probe.direct3d) {
        appendLine("DirectX ${support.version} : ${describe(support)}")
        if (support.missing.isNotEmpty()) appendLine("  Manque : ${support.missing.joinToString(", ")}")
    }
}.trimEnd()

private fun deviceFacts(hardware: Hardware, probe: Probe): List<Pair<String, String>> = listOf(
    "Marque et modèle" to "${Build.MANUFACTURER.replaceFirstChar(Char::uppercase)} ${Build.MODEL}",
    "Système" to "Android ${Build.VERSION.RELEASE} (API ${hardware.androidApi})",
    "Processeur" to (chipName(hardware.soc)?.let { "$it (${hardware.soc})" } ?: hardware.soc),
    "Graphismes" to probe.gpu.ifEmpty { "aucun pilote Vulkan" },
    "Pilote" to probe.driver.ifEmpty { "inconnu" },
    "Vulkan" to probe.vulkan.ifEmpty { "absent" },
    "Mémoire" to readableSize(hardware.ramMb.toLong() shl 20),
    "Écran" to "${hardware.displayWidth} × ${hardware.displayHeight}, ${hardware.refreshHz.toInt()} Hz${if (hardware.hdr) ", HDR" else ""}",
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
            ScreenTitle("Infos de l'appareil", model::back) {
                ActionButton("Exporter", { export.launch("directec-appareil.txt") }, isEnabled = report != null)
            }
        }
        val (known, found) = (hardware ?: return@LazyColumn) to (probe ?: return@LazyColumn)
        item {
            Panel(Modifier.fillMaxWidth(), "Ce téléphone") {
                for ((name, value) in deviceFacts(known, found)) FactRow(name, value)
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Compatibilité DirectX") {
                for (support in found.direct3d) DirectXRow(support)
                Help("Calculé avec le pilote graphique du système et les conditions exactes de DXVK et de VKD3D-Proton. Un autre pilote, comme Turnip, peut donner un autre résultat.")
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
        if (support.missing.isNotEmpty()) Help("Manque au pilote : ${support.missing.joinToString(", ")}")
    }
    Badge(if (support.works) "Oui" else "Non", isWarning = !support.works)
}

@Composable
fun UpdatesScreen(model: AppModel) {
    val state by model.updates.state.collectAsStateWithLifecycle()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle("Mises à jour", model::back) }
        item {
            Panel(Modifier.fillMaxWidth(), "DirectEC ${BuildConfig.VERSION_NAME}") {
                when (val current = state) {
                    UpdateState.Unknown -> Text("Cherche une version plus récente sur la page GitHub de DirectEC.")
                    UpdateState.Searching -> Text("Recherche…")
                    UpdateState.Current -> Text("Tu as la dernière version.")
                    is UpdateState.Available -> {
                        Text("La version ${current.update.version} est disponible (${readableSize(current.update.bytes)}).")
                        ActionButton("Télécharger et installer", { model.update(current.update) }, isMain = true)
                    }
                    is UpdateState.Downloading -> {
                        Text("Téléchargement : ${readableSize(current.bytes)} sur ${readableSize(current.total)}")
                        Bar(current.bytes.toFloat() / current.total.coerceAtLeast(1))
                    }
                    UpdateState.Installing -> Text("Android te demande de confirmer l'installation. DirectEC se ferme ensuite.")
                    is UpdateState.Failed -> Text(explain(current.problem), color = MaterialTheme.colorScheme.error)
                }
                val isBusy = state is UpdateState.Searching || state is UpdateState.Downloading || state is UpdateState.Installing
                if (!isBusy) ActionButton("Vérifier maintenant", model::searchUpdate)
                Help("DirectEC ne vérifie jamais tout seul. Tes jeux, tes sauvegardes et tes composants sont gardés.")
            }
        }
    }
}

private fun explain(problem: UpdateProblem): String = when (problem) {
    UpdateProblem.Unreachable -> "Les mises à jour ne sont pas joignables pour le moment. Vérifie le réseau, puis réessaie."
    UpdateProblem.Incomplete -> "Fichier incomplet ou modifié : son empreinte ne correspond pas. Rien n'a été installé."
    UpdateProblem.NotOurs -> "Ce fichier n'a pas la signature de ta version de DirectEC. Rien n'a été installé."
    UpdateProblem.Refused -> "Android n'a pas installé la mise à jour. Vérifie qu'il autorise DirectEC à installer des applications."
}

/** The texts of the application. Titles start with a sharp. */
@Composable
fun LegalScreen(model: AppModel, text: LegalText) {
    val assets = LocalContext.current.assets
    val lines by produceState(emptyList<String>(), text) {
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
