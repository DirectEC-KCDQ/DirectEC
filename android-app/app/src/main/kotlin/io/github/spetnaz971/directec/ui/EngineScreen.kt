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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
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
import io.github.spetnaz971.directec.data.CUSTOM
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.CustomTranslation
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.PRESET
import io.github.spetnaz971.directec.data.Setting
import io.github.spetnaz971.directec.data.Translator
import io.github.spetnaz971.directec.data.Volume
import io.github.spetnaz971.directec.data.buildTraits
import io.github.spetnaz971.directec.data.describeTraits
import io.github.spetnaz971.directec.data.engineSettings
import io.github.spetnaz971.directec.data.jsonOf
import io.github.spetnaz971.directec.data.presetChange
import io.github.spetnaz971.directec.data.text
import io.github.spetnaz971.directec.data.titleOf
import io.github.spetnaz971.directec.data.translationPresets
import io.github.spetnaz971.directec.data.variablesOf
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

private const val COMPONENTS = "Composants"

@Composable
fun EngineScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    val resolved = resolvedSettings(model, game)
    val usual = resolvedSettings(model, game, JsonObject(emptyMap()))
    val fresh by model.setup.fresh.collectAsStateWithLifecycle()
    val searched = rememberTextFieldState()
    val search = searched.content
    val modules = arrayOf(tr("Modules Windows"), tr("DirectX, Visual C++ et XAudio de Microsoft."))
    val isCustom = resolved?.settings?.text(PRESET) == CUSTOM
    val groups = engineSettings.mapNotNull { group ->
        val visible = group.settings.filter { it !is Setting.Custom || isCustom || search.isNotBlank() }
        val found = visible.filter { isFound(search, group.title, it.label, it.help, *choices(it)) }
        val hasModules = group.title == tr(COMPONENTS) && isFound(search, group.title, *modules)
        if (found.isEmpty() && !hasModules) null else Triple(group.title, found, hasModules)
    }
    val (short, whole) = rememberLazyListState() to rememberLazyListState()
    val state = if (resolved != null && usual != null) whole else short
    LazyColumn(Modifier.fillMaxSize(), state, screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Moteur PC"), model::back) }
        item { Help(tr("{0}. Appliqué au prochain lancement.", game.name)) }
        item(key = "search") { SearchField(searched) }
        if (groups.isEmpty()) item(key = "nothing") { NothingFound(search) }
        if (resolved != null && usual != null) {
            items(groups, key = { it.first }) { (title, settings, hasModules) ->
                Panel(Modifier.fillMaxWidth(), title) {
                    Ruled(settings) { setting ->
                        key(setting.label) {
                            SettingRow(model, setting, game, resolved, usual, installed.orEmpty(), fresh) { changes ->
                                val isAutomatic = (setting as? Setting.Choice)?.isAutomatic == true
                                model.change(
                                    game,
                                    changes.mapValues { (key, value) ->
                                        value.takeIf { isAutomatic || key !in setting.keys || it != usual.settings[key] }
                                    },
                                )
                            }
                        }
                    }
                    if (hasModules) {
                        if (settings.isNotEmpty()) Rule()
                        if (fresh.any { it.startsWith("windows-modules/") }) NewMark(tr("Nouveau module disponible."))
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
    usual: Resolved,
    installed: List<Component>,
    fresh: Set<String>,
    change: (Map<String, JsonElement?>) -> Unit,
) {
    val key = setting.keys.first()
    val set = { value: JsonElement -> change(mapOf(key to value)) }
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                when (setting) {
                    is Setting.Toggle -> {
                        var asked by remember(resolved) { mutableStateOf<Boolean?>(null) }
                        SwitchRow(setting.label, asked ?: (resolved.value(key) == setting.on), {
                            asked = it
                            set(if (it) setting.on else setting.off)
                        }, setting.help)
                    }
                    is Setting.Component -> {
                        val catalog by model.setup.catalog.collectAsStateWithLifecycle()
                        val traits = installed.filter { it.kind == setting.kind }.associate { it.id to it.traits }
                        PickRow(
                            setting.label, setting.help, versions(setting.kind, installed, fresh, catalog), resolved.value(key)?.contentOrNull,
                            { set(JsonPrimitive(it)) }, isNew = { "${setting.kind}/$it" in fresh },
                            detailOf = { describeTraits(traits[it].orEmpty()) },
                            legend = buildTraits(traits.values.flatten()).map { it.explanation },
                        )
                    }
                    is Setting.Custom -> CustomRow(model, setting, game, resolved, change)
                    else -> {
                        Text(setting.label, style = MaterialTheme.typography.titleMedium)
                        Help(setting.help)
                    }
                }
            }
            if (key == PRESET && key in game.player) ActionButton(tr("Auto"), { change(mapOf(key to null)) })
        }
        when (setting) {
            is Setting.Choice -> {
                val automatic = setting.options.first().first.takeIf { setting.isAutomatic }
                val selected = automatic?.takeIf { key !in game.player } ?: setting.keys.map { resolved.value(it) }
                Choice(setting.optionsFor(usual.settings), selected, { values ->
                    change(
                        when {
                            key == PRESET -> presetChange(resolved.settings, values.single()?.content.orEmpty())
                            values == automatic -> setting.keys.associateWith { null }
                            else -> setting.keys.zip(values).toMap()
                        },
                    )
                })
            }
            is Setting.Volume -> VolumeChoice(model, resolved.value(key)?.contentOrNull.orEmpty()) { set(JsonPrimitive(it)) }
            is Setting.Text -> TextSetting(resolved.value(key)?.contentOrNull.orEmpty()) { set(JsonPrimitive(it)) }
            is Setting.Variables -> VariableList(variablesOf(game.player[key]), setting.format) { lines ->
                change(mapOf(key to lines.takeIf { it.isNotEmpty() }?.let(::jsonOf)))
            }
            is Setting.Toggle, is Setting.Component, is Setting.Custom -> Unit
        }
    }
}

@Composable
private fun CustomRow(model: AppModel, setting: Setting, game: Game, resolved: Resolved, change: (Map<String, JsonElement?>) -> Unit) {
    val custom = CustomTranslation(resolved.settings)
    val base = translationPresets.find { it.first == custom.base }?.second.orEmpty()
    LinkRow(setting.label, tr("D'après « {0} ». Réglages modifiés : {1}.", base, custom.variables.size), {
        if (resolved.settings.text(PRESET) != CUSTOM) change(presetChange(resolved.settings, CUSTOM))
        model.open(Screen.Translation(game.id))
    })
}

private fun choices(setting: Setting): Array<String> = when (setting) {
    is Setting.Choice -> setting.options.map { it.second }
    is Setting.Custom -> Translator.entries.flatMap { it.options }.flatMap { listOf(it.label, it.variable) }
    else -> emptyList()
}.toTypedArray()

private fun versions(kind: String, installed: List<Component>, fresh: Set<String>, catalog: Catalog): List<Pair<String, String>> = buildList {
    add("" to tr("Automatique"))
    if (kind == "gpu-driver") add("system" to tr("Pilote du téléphone"))
    installed.filter { it.kind == kind }.sortedByDescending { it.key in fresh }.mapTo(this) { it.id to catalog.titleOf(it) }
}

@Composable
private fun VolumeChoice(model: AppModel, selected: String, onSelect: (String) -> Unit) {
    val context = LocalContext.current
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
        found.isEmpty() -> Help(tr("Connecte un disque USB ou insère une carte mémoire."))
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
private fun TextSetting(saved: String, onSave: (String) -> Unit) {
    val state = remember(saved) { TextFieldState(saved) }
    val text = state.content
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Field(state, Modifier.weight(1f))
        if (text != saved) ActionButton("OK", { onSave(text) }, isMain = true)
    }
}
