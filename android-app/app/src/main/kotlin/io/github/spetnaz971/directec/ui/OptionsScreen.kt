// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Rotation
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.data.batteryExclusion
import io.github.spetnaz971.directec.data.gameSpaceOf
import io.github.spetnaz971.directec.data.savesBattery
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val SHOWN_LINES = 400

@Composable
fun OptionsScreen(model: AppModel) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val change = model.preferences::change
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Paramètres"), onBack = null) }
        item {
            Panel(Modifier.fillMaxWidth()) {
                LinkRow(tr("Personnaliser"), tr("Fond d'écran et sons des touches"), { model.open(Screen.Personalize) }) {
                    Image(rememberTile(options.wallpaper), null, Modifier.size(80.dp, 36.dp).clip(RoundedCornerShape(10.dp)), contentScale = ContentScale.Crop)
                }
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Mode de rotation")) {
                Choice(Rotation.entries.map { it to it.label }, options.rotation, { change { old -> old.copy(rotation = it) } })
                Help(
                    when (options.rotation) {
                        Rotation.System -> tr("Les menus suivent l'orientation du téléphone.")
                        Rotation.Vertical -> tr("Menus à la verticale. Les jeux s'affichent toujours à l'horizontale.")
                        Rotation.Console -> tr("Menus à l'horizontale, comme sur une console.")
                    },
                )
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Langue")) {
                Choice(Language.entries.map { it to it.label }, options.language, { change { old -> old.copy(language = it) } })
                Help(tr("Langue de l'application. Langue des jeux : « Moteur PC »."))
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Apparence")) {
                Choice(Theme.entries.map { it to it.label }, options.theme, { change { old -> old.copy(theme = it) } })
                Rule()
                SwitchRow(
                    tr("Animation d'ouverture"), options.playsOpening,
                    { change { old -> old.copy(playsOpening = it) } }, tr("Deux secondes. Touche l'écran pour la passer."),
                )
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Sons")) {
                SwitchRow(
                    tr("Sons des touches"), options.playsSounds, { change { old -> old.copy(playsSounds = it) } },
                    tr("Sons de navigation et d'alerte."),
                )
                Rule()
                SwitchRow(
                    tr("Touches de la manette"), options.playsPadSounds, { change { old -> old.copy(playsPadSounds = it) } },
                    tr("Son et retour haptique à l'appui des touches."),
                )
                Rule()
                SwitchRow(
                    tr("Téléchargement terminé"), options.playsDownloadSound, { change { old -> old.copy(playsDownloadSound = it) } },
                    tr("Son à la fin d'un téléchargement ou d'une préparation."),
                )
                Help(tr("Dans les menus uniquement, jamais en jeu."))
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("En jeu")) {
                SwitchRow(
                    tr("Boutons virtuels"), options.showsTouchPad,
                    { change { old -> old.copy(showsTouchPad = it) } }, tr("Affichés quand aucune manette n'est branchée."),
                )
                Rule()
                SwitchRow(
                    tr("Manettes vues comme des Xbox"), options.actsAsXbox,
                    { change { old -> old.copy(actsAsXbox = it) } }, tr("Pour une compatibilité maximale."),
                )
                Help(tr("Le HUD (IPS, CPU, GPU, températures, consommation) s'active en jeu depuis la barre latérale : geste Retour, ou bouton Xbox de la manette."))
            }
        }
        item { PhonePanel() }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Clavier physique")) {
                Choice(
                    KeyboardLayout.entries.map { it to it.label }, options.keyboard,
                    { change { old -> old.copy(keyboard = it) } },
                )
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("En ligne")) {
                SwitchRow(
                    tr("Pochettes en ligne"), options.looksForCovers == true, { model.lookForCovers(it) },
                    tr("Le nom des jeux sans pochette est envoyé à la boutique Steam, sans compte."),
                )
                Rule()
                SwitchRow(
                    "Direct Shaders Delivery", options.receivesShaders == true, { model.receiveShaders(it) },
                    tr("Télécharge les shaders adaptés depuis la bibliothèque DSD."),
                )
            }
        }
        item {
            Panel(Modifier.fillMaxWidth()) {
                LinkRow(tr("Stockage"), tr("Espace utilisé, composants et cache"), { model.open(Screen.Storage) })
                Rule()
                LinkRow(tr("Aide"), tr("Signaler un problème, journal, info-bulles"), { model.open(Screen.Feedback) })
                Rule()
                LinkRow(tr("À propos"), tr("Appareil, mises à jour, contrat, confidentialité, licences"), { model.open(Screen.About) })
            }
        }
    }
}

@Composable
private fun PhonePanel() {
    val context = LocalContext.current
    val space = remember { gameSpaceOf(context) }
    var isLimited by remember { mutableStateOf(savesBattery(context)) }
    LifecycleResumeEffect(Unit) {
        isLimited = savesBattery(context)
        onPauseOrDispose {}
    }
    fun open(intent: Intent) = try {
        context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        context.startActivity(Intent(Settings.ACTION_SETTINGS))
    }
    Panel(Modifier.fillMaxWidth(), tr("Performances du téléphone")) {
        LinkRow(
            tr("Économie d'énergie"),
            if (isLimited) tr("Empêche Android de ralentir les jeux.") else tr("Désactivée pour DirectEC."),
            { open(batteryExclusion(context)) },
        )
        if (space != null) {
            Rule()
            LinkRow(space.name, tr("Ajoute DirectEC à l'espace de jeu pour profiter de ses modes rapides."), { open(space.intent) })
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
                ActionButton(tr("Exporter"), { export.launch("directec.log") }, isEnabled = !lines.isNullOrEmpty())
            }
        }
        val shown = lines
        item { Help(tr("Les jetons, les mots de passe et les numéros de compte Steam sont masqués avant l'enregistrement.")) }
        if (shown != null && shown.all(String::isBlank)) item { Text(tr("Le journal est vide : lance d'abord un jeu.")) }
        items(shown.orEmpty()) {
            Text(it, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
        }
    }
}

private val half = Regex(""" \((32|64)[^)]*\)$""")

@Composable
fun ComponentLicencesScreen(model: AppModel) {
    val links = LocalUriHandler.current
    val catalog by model.setup.catalog.collectAsStateWithLifecycle()
    val (modules, components) = catalog.components.partition { it.kind == "windows-modules" && "Microsoft" in it.license }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item { ScreenTitle(tr("Licences et mentions légales"), model::back) }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Dans l'application")) {
                Text(tr("DirectEC contient des bibliothèques libres. Merci à leurs auteurs."))
                ActionButton(tr("Lire leurs licences"), { model.open(Screen.Licences) })
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Noto Emoji animés")) {
                Text(tr("Dessins de Google, sous licence CC BY 4.0. DirectEC les a réduits et convertis en WebP."))
                ActionButton(tr("Page du projet"), { links.openUri("https://googlefonts.github.io/noto-emoji-animation/") })
                ActionButton(tr("Licence"), { links.openUri("https://creativecommons.org/licenses/by/4.0/deed.fr") })
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Fluent Emoji") {
                Text(tr("Dessin de Microsoft, sous licence MIT : la main. DirectEC l'a réduite et animée."))
                ActionButton(tr("Page du projet"), { links.openUri("https://github.com/microsoft/fluentui-emoji") })
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Android") {
                Text(tr("Le robot de l'icône de Direct'Doctor est adapté d'une œuvre créée et partagée par Google, utilisée selon la licence Creative Commons Attribution 3.0."))
                ActionButton(tr("Licence"), { links.openUri("https://creativecommons.org/licenses/by/3.0/deed.fr") })
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), "Steam") {
                Text("©2026 Valve Corporation. Steam and the Steam logo are trademarks and/or registered trademarks of Valve Corporation in the U.S. and/or other countries.")
                Help(tr("DirectEC n'est ni édité ni approuvé par Valve."))
            }
        }
        item { Text(tr("Logiciels libres que DirectEC télécharge, chez leurs éditeurs ou dans son propre dépôt :")) }
        items(components.distinctBy { it.name.replace(half, "") }, key = { it.id }) {
            Panel(Modifier.fillMaxWidth(), tr(it.name).replace(half, "")) {
                Text(tr("Licence {0}", it.license))
                ActionButton(tr("Page du projet"), { links.openUri(it.homepage) })
            }
        }
        if (modules.isNotEmpty()) {
            item {
                Panel(Modifier.fillMaxWidth(), tr("Modules Windows")) {
                    Text(tr("Bibliothèques propriétaires de Microsoft, téléchargées depuis ses serveurs à ta demande."))
                    Text(modules.joinToString("\n") { tr(it.name) }, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

@Composable
fun LicencesScreen(model: AppModel) {
    val assets = LocalContext.current.assets
    val lines by produceState(emptyList<String>()) {
        value = withContext(Dispatchers.IO) { assets.open("runtime/licences.txt").bufferedReader().use { it.readLines() } }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding) {
        item { ScreenTitle(tr("Dans l'application"), model::back) }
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
