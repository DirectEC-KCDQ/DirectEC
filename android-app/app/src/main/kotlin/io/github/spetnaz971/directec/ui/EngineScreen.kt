// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.compose.currentStateAsState
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.Resolved
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Setting
import io.github.spetnaz971.directec.data.Volume
import io.github.spetnaz971.directec.data.engineSettings
import io.github.spetnaz971.directec.data.textToVariables
import io.github.spetnaz971.directec.data.variablesToText
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull

private const val COMPONENTS = "Composants"

/** Everything that can be changed. What the player leaves alone follows the profiles. */
@Composable
fun EngineScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    val resolved = resolvedSettings(model, game)
    val fresh by model.setup.fresh.collectAsStateWithLifecycle()
    var search by rememberSaveable { mutableStateOf("") }
    val modules = arrayOf(tr("Modules Windows"), tr("DirectX, Visual C++ et XAudio de Microsoft."))
    val groups = engineSettings.mapNotNull { group ->
        val found = group.settings.filter { isFound(search, group.title, it.label, it.help, *choices(it)) }
        val hasModules = group.title == tr(COMPONENTS) && isFound(search, group.title, *modules)
        if (found.isEmpty() && !hasModules) null else Triple(group.title, found, hasModules)
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Moteur PC"), model::back, emoji = Emoji.Settings) }
        item { Help(tr("{0}. Pris en compte au prochain lancement. Un réglage modifié porte un bouton « Auto » qui rend la main à DirectEC.", game.name)) }
        item(key = "search") { SearchField(search) { search = it } }
        if (groups.isEmpty()) item(key = "nothing") { NothingFound(search) }
        if (resolved != null) {
            items(groups, key = { it.first }) { (title, settings, hasModules) ->
                Panel(Modifier.fillMaxWidth(), title) {
                    for (setting in settings) key(setting.label) {
                        SettingRow(model, setting, game, resolved, installed.orEmpty(), fresh) { model.change(game, it) }
                    }
                    if (hasModules) {
                        if (fresh.any { it.startsWith("windows-modules/") }) NewMark(tr("Un nouveau module attend d'être utilisé."))
                        Line(modules[0], modules[1]) {
                            ActionButton(tr("Choisir"), { model.open(Screen.Modules(game.id)) })
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingRow(
    model: AppModel,
    setting: Setting,
    game: Game,
    resolved: Resolved,
    installed: List<Component>,
    fresh: Set<String>,
    change: (Map<String, JsonElement?>) -> Unit,
) {
    val key = setting.keys.first()
    val set = { value: JsonElement -> change(mapOf(key to value)) }
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                if (setting is Setting.Toggle) {
                    SwitchRow(setting.label, resolved.value(key)?.booleanOrNull == true, { set(JsonPrimitive(it)) }, setting.help)
                } else {
                    Text(setting.label, style = MaterialTheme.typography.titleMedium)
                    Help(setting.help)
                }
            }
            if (setting.keys.any { it in game.player }) {
                ActionButton(tr("Auto"), { change(setting.keys.associateWith { null }) })
            }
        }
        when (setting) {
            is Setting.Choice -> Choice(setting.options, setting.keys.map { resolved.value(it) }, { values ->
                change(setting.keys.zip(values).toMap())
            })
            is Setting.Component -> Choice(
                versions(setting.kind, installed, fresh),
                resolved.value(key)?.contentOrNull,
                { set(JsonPrimitive(it)) },
                isNew = { "${setting.kind}/$it" in fresh },
            )
            is Setting.Volume -> VolumeChoice(model, resolved.value(key)?.contentOrNull.orEmpty()) { set(JsonPrimitive(it)) }
            is Setting.Text -> TextSetting(resolved.value(key)?.contentOrNull.orEmpty(), true) { set(JsonPrimitive(it)) }
            is Setting.Variables -> TextSetting(variablesToText(resolved.settings[key]), false) { set(textToVariables(it)) }
            is Setting.Toggle -> Unit
        }
    }
}

/** Names of the values, where there are some: "FSR" leads to its setting. */
private fun choices(setting: Setting): Array<String> =
    (setting as? Setting.Choice)?.options.orEmpty().map { it.second }.toTypedArray()

/** The new ones first. */
private fun versions(kind: String, installed: List<Component>, fresh: Set<String>): List<Pair<String, String>> = buildList {
    add("" to tr("Automatique"))
    if (kind == "gpu-driver") add("system" to tr("Pilote du téléphone"))
    installed.filter { it.kind == kind }.sortedByDescending { it.key in fresh }.mapTo(this) { it.id to tr(it.version) }
}

@Composable
private fun VolumeChoice(model: AppModel, selected: String, onSelect: (String) -> Unit) {
    val context = LocalContext.current
    // Disks come and go, and the permission is given elsewhere.
    val state by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val volumes by produceState<List<Volume>?>(null, state) { value = model.volumes() }
    val found = volumes ?: return
    val usable = found.mapNotNull { volume ->
        volume.folder?.let { it to tr("{0} · {1} libres", volume.name, readableSize(volume.free)) }
    }
    val absent = listOf(selected to tr("Disque débranché")).filter { selected.isNotEmpty() && usable.none { it.first == selected } }
    Choice(listOf("" to tr("Téléphone")) + usable + absent, selected, onSelect)
    val refused = found.filter { it.folder == null }
    when {
        found.isEmpty() -> Help(tr("Branche un disque USB ou insère une carte, puis reviens ici."))
        refused.any { it.canAsk } -> {
            Help(tr("{0} : Android demande d'autoriser DirectEC à accéder aux fichiers.", refused.joinToString(", ") { it.name }))
            ActionButton(tr("Autoriser"), {
                val page = Uri.fromParts("package", context.packageName, null)
                context.startActivity(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, page))
            })
        }
        refused.isNotEmpty() -> Help(tr("{0} : impossible d'y écrire.", refused.joinToString(", ") { it.name }))
    }
}

@Composable
private fun TextSetting(saved: String, isSingleLine: Boolean, onSave: (String) -> Unit) {
    var text by remember(saved) { mutableStateOf(saved) }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        OutlinedTextField(text, { text = it }, Modifier.weight(1f), singleLine = isSingleLine)
        if (text != saved) ActionButton("OK", { onSave(text) }, isMain = true)
    }
}
