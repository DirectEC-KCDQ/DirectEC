// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.BuildConfig
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Theme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The end of the log says why a game stopped. */
private const val SHOWN_LINES = 400

@Composable
fun OptionsScreen(model: AppModel) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val change = model.preferences::change
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle("Réglages", onBack = null, emoji = Emoji.Settings) }
        item {
            Panel(Modifier.fillMaxWidth(), "Apparence") {
                Choice(Theme.entries.map { it to it.label }, options.theme, { change { old -> old.copy(theme = it) } })
                SwitchRow(
                    "Animation d'ouverture", options.playsOpening,
                    { change { old -> old.copy(playsOpening = it) } }, "Deux secondes. Touche l'écran pour la passer.",
                )
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "En jeu") {
                SwitchRow(
                    "Boutons virtuels", options.showsTouchPad,
                    { change { old -> old.copy(showsTouchPad = it) } }, "Affichée quand aucune manette n'est branchée.",
                )
                SwitchRow(
                    "Manettes vues comme des Xbox", options.actsAsXbox,
                    { change { old -> old.copy(actsAsXbox = it) } }, "Tous les jeux connaissent cette manette.",
                )
                Help("Le HUD (IPS, CPU, GPU, températures, consommation) s'active pendant le jeu, dans la barre latérale : geste Retour, ou Select et Start ensemble.")
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Clavier physique") {
                Choice(
                    KeyboardLayout.entries.map { it to it.label }, options.keyboard,
                    { change { old -> old.copy(keyboard = it) } },
                )
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Aide et confidentialité") {
                SwitchRow(
                    "Pochettes en ligne", options.looksForCovers == true, { model.lookForCovers(it) },
                    "Le nom des jeux sans pochette est envoyé à la boutique Steam, sans compte.",
                )
                SwitchRow(
                    "Shaders des autres joueurs", options.receivesShaders == true, { model.receiveShaders(it) },
                    "Demandés à GitHub en Wi-Fi, une fois par jour et par jeu, sans compte.",
                )
                ActionButton("Revoir les info-bulles", { model.preferences.changeSeenTips(emptySet()) })
            }
        }
        hardware?.let {
            item {
                Panel(Modifier.fillMaxWidth(), "Ce téléphone") {
                    Text("Processeur : ${it.soc}")
                    Text("Graphismes : ${it.gpu.ifEmpty { "aucun pilote Vulkan" }}")
                    Text("Mémoire : ${readableSize(it.ramMb.toLong() shl 20)}")
                    Text("Écran : ${it.displayWidth} × ${it.displayHeight}, ${it.refreshHz.toInt()} Hz${if (it.hdr) ", HDR" else ""}")
                }
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "À propos") {
                // On white: a part of its name is dark.
                Surface(shape = MaterialTheme.shapes.medium, color = Color.White) {
                    Image(painterResource(R.drawable.logo), "Logo de DirectEC", Modifier.padding(16.dp).height(120.dp))
                }
                Text("DirectEC ${BuildConfig.VERSION_NAME}")
                Help("Aucun compte, aucune publicité, aucun pisteur. DirectEC ne se connecte que pour télécharger un composant, afficher les actualités, chercher une pochette ou recevoir des shaders, et seulement avec ton accord.")
                ActionButton("Journal Direct Debug", { model.open(Screen.Log) })
                ActionButton("Licences des composants", { model.open(Screen.About) })
            }
        }
    }
}

@Composable
fun LogScreen(model: AppModel) {
    val lines by produceState<List<String>?>(null) { value = model.lastLog().lines().takeLast(SHOWN_LINES) }
    val export = rememberLauncherForActivityResult(CreateDocument("text/plain")) { it?.let(model::exportLog) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding) {
        item {
            ScreenTitle("Direct Debug", model::back) {
                ActionButton("Exporter", { export.launch("directec.log") }, isEnabled = !lines.isNullOrEmpty())
            }
        }
        val shown = lines
        item { Help("Les jetons, les mots de passe et les numéros de compte Steam sont masqués avant l'enregistrement.") }
        if (shown != null && shown.all(String::isBlank)) item { Text("Le journal est vide : lance d'abord un jeu.") }
        items(shown.orEmpty()) {
            Text(it, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
fun AboutScreen(model: AppModel) {
    val links = LocalUriHandler.current
    val catalog by model.setup.catalog.collectAsStateWithLifecycle()
    val (modules, components) = catalog.components.partition { it.kind == "windows-modules" }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item { ScreenTitle("Licences", model::back) }
        item {
            Panel(Modifier.fillMaxWidth(), "Dans l'application") {
                Text("DirectEC contient des bibliothèques libres. Merci à leurs auteurs.")
                ActionButton("Lire leurs licences", { model.open(Screen.Licences) })
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Noto Emoji animés") {
                Text("Dessins de Google, sous licence CC BY 4.0. DirectEC les a réduits et convertis en WebP.")
                ActionButton("Page du projet", { links.openUri("https://googlefonts.github.io/noto-emoji-animation/") })
                ActionButton("Licence", { links.openUri("https://creativecommons.org/licenses/by/4.0/deed.fr") })
            }
        }
        item { Text("Logiciels libres que DirectEC télécharge, chez leurs éditeurs ou dans son propre dépôt :") }
        items(components, key = { it.id }) {
            Panel(Modifier.fillMaxWidth(), it.name) {
                Text("Licence ${it.license}")
                ActionButton("Page du projet", { links.openUri(it.homepage) })
            }
        }
        if (modules.isNotEmpty()) {
            item {
                Panel(Modifier.fillMaxWidth(), "Modules Windows") {
                    Text("Ces bibliothèques appartiennent à Microsoft et ne sont pas libres. Ton téléphone les prend sur les serveurs de Microsoft, seulement si tu les demandes.")
                    Text(modules.joinToString("\n") { it.name }, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

/** Made by tools/licences.py. */
@Composable
fun LicencesScreen(model: AppModel) {
    val assets = LocalContext.current.assets
    val lines by produceState(emptyList<String>()) {
        value = withContext(Dispatchers.IO) { assets.open("runtime/licences.txt").bufferedReader().use { it.readLines() } }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding) {
        item { ScreenTitle("Dans l'application", model::back) }
        items(lines) {
            val isName = it.startsWith("■")
            Text(
                it,
                color = if (isName) MaterialTheme.colorScheme.primary else Color.Unspecified,
                style = if (isName) MaterialTheme.typography.titleSmall else MaterialTheme.typography.bodySmall,
            )
        }
    }
}
