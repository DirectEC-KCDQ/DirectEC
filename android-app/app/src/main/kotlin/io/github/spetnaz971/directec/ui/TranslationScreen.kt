// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.TranslationTuning
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.CustomTranslation
import io.github.spetnaz971.directec.data.TranslationOption
import io.github.spetnaz971.directec.data.TranslationSection
import io.github.spetnaz971.directec.data.Translator
import io.github.spetnaz971.directec.data.textToVariables
import io.github.spetnaz971.directec.data.translationPresets
import io.github.spetnaz971.directec.data.translatorOf
import io.github.spetnaz971.directec.data.variablesToText
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

private class Page(val title: String, val note: String?, val changes: Int, val content: @Composable () -> Unit)

@Composable
fun TranslationScreen(model: AppModel, id: String, isWide: Boolean) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    val resolved = resolvedSettings(model, game) ?: return
    val presets by produceState(emptyMap<String, TranslationTuning>()) { value = model.translationPresets() }
    if (presets.isEmpty()) return
    val used = translatorOf(game, resolved.settings, installed.orEmpty().map { it.kind }.toSet())
    var shown by rememberSaveable { mutableStateOf(used) }
    var current by rememberSaveable { mutableIntStateOf(0) }
    val custom = remember(resolved, presets) { CustomTranslation(resolved.settings, presets) }
    val change: (Map<String, JsonElement?>) -> Unit = { model.change(game, it) }
    val pages = pages(shown, shown.sectionsFor(game), custom, isWide, change)
    val page = pages.getOrElse(current) { pages.first() }
    val note = if (shown == used) tr("{0} traduit ce jeu.", used.title) else tr("{0} n'est pas utilisé par ce jeu.", shown.title)
    val sides = @Composable {
        TwoSides(Translator.Fex.title, Translator.Box64.title, shown == Translator.Box64, {
            shown = if (it) Translator.Box64 else Translator.Fex
            current = 0
        })
    }
    if (isWide) {
        Column(Modifier.fillMaxSize().padding(horizontal = 20.dp)) {
            ScreenTitle(tr("Traduction personnalisée"), model::back) {
                Help(note, Modifier.widthIn(max = 180.dp))
                sides()
            }
            Row(Modifier.fillMaxSize(), Arrangement.spacedBy(20.dp)) {
                Column(
                    Modifier.width(208.dp).fillMaxHeight().verticalScroll(rememberScrollState()).selectableGroup().padding(bottom = 24.dp),
                    Arrangement.spacedBy(2.dp),
                ) {
                    pages.forEachIndexed { index, one -> PageRow(one, one === page) { current = index } }
                }
                key(shown, current) {
                    Column(Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
                        Panel(Modifier.fillMaxWidth()) { page.content() }
                    }
                }
            }
        }
    } else {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding), Arrangement.spacedBy(16.dp)) {
            ScreenTitle(tr("Traduction personnalisée"), model::back)
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                sides()
                Help(note, Modifier.weight(1f))
            }
            val names = pages.mapIndexed { index, one -> index to if (one.changes > 0) "${one.title} · ${one.changes}" else one.title }
            Choice(names, pages.indexOf(page), { current = it })
            Panel(Modifier.fillMaxWidth()) { page.content() }
        }
    }
}

private fun pages(
    translator: Translator,
    sections: List<TranslationSection>,
    custom: CustomTranslation,
    isWide: Boolean,
    change: (Map<String, JsonElement?>) -> Unit,
): List<Page> {
    val presets = translationPresets
    val base = presets.find { it.first == custom.base }?.second
    val first = Page(tr("Base"), base, 0) { BasePage(translator, sections, custom, isWide, change) }
    val others = custom.others(translator)
    return listOf(first) + sections.mapIndexed { index, section ->
        val isLast = index == sections.lastIndex
        Page(section.title, null, custom.changesIn(section) + if (isLast) others.size else 0) {
            Ruled(section.options) { option -> key(option.variable) { OptionLine(option, custom, change) } }
            if (isLast) {
                Rule()
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Text(tr("Autres variables"), style = MaterialTheme.typography.titleMedium)
                    Help(tr("Une par ligne, d'après la documentation de {0} : {1}NOM=valeur", translator.title, translator.prefix))
                    key(translator) {
                        TextSetting(variablesToText(JsonObject(others.mapValues { JsonPrimitive(it.value) })), false) {
                            change(custom.withOthers(translator, textToVariables(it)))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun BasePage(
    translator: Translator,
    sections: List<TranslationSection>,
    custom: CustomTranslation,
    isWide: Boolean,
    change: (Map<String, JsonElement?>) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(tr("Partir de"), style = MaterialTheme.typography.titleMedium)
        Help(tr("Tes changements s'ajoutent à ce préréglage."))
    }
    val notes = mapOf(
        "extreme" to tr("Le plus rapide."), "performance" to tr("Rapide et sûr."),
        "stable" to tr("L'équilibre."), "compatible" to tr("Le plus sûr."),
    )
    Column(Modifier.selectableGroup(), Arrangement.spacedBy(8.dp)) {
        for (line in translationPresets.chunked(if (isWide) 4 else 2)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((preset, name) in line) {
                    PresetCard(name, notes.getValue(preset), preset == custom.base, Modifier.weight(1f)) {
                        change(CustomTranslation.startingFrom(preset))
                    }
                }
            }
        }
    }
    Rule()
    val changes = custom.changesOf(translator)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(tr("Réglages modifiés : {0}", changes), style = MaterialTheme.typography.titleMedium)
            val where = sections.filter { custom.changesIn(it) > 0 }.map { it.title } +
                listOfNotNull(tr("Autres variables").takeIf { custom.others(translator).isNotEmpty() })
            Help(if (changes == 0) tr("Choisis une section pour ajuster {0}.", translator.title) else where.joinToString(", "))
        }
        if (changes > 0) ActionButton(tr("Tout rétablir"), { change(custom.without(translator)) })
    }
}

@Composable
private fun PresetCard(name: String, note: String, isSelected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.medium
    Column(
        modifier
            .focusFrame(source, shape, growth = 1f)
            .background(if (isSelected) colors.secondaryContainer else colors.surfaceContainerHigh, shape)
            .selectable(isSelected, source, null, role = Role.RadioButton, onClick = onClick)
            .padding(14.dp),
        Arrangement.spacedBy(2.dp),
    ) {
        val color = if (isSelected) colors.onSecondaryContainer else colors.onSurface
        Text(name, color = color, maxLines = 1, style = MaterialTheme.typography.titleMedium)
        Text(note, color = if (isSelected) color else colors.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun PageRow(page: Page, isSelected: Boolean, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val isFocused by source.collectIsFocusedAsState()
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.small
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .background(if (isSelected) colors.secondaryContainer else Color.Transparent, shape)
            .border(2.dp, if (isFocused) colors.primary else Color.Transparent, shape)
            .selectable(isSelected, source, null, role = Role.Tab, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Text(
            page.title, Modifier.weight(1f), color = if (isSelected) colors.onSecondaryContainer else colors.onSurface,
            fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium, style = MaterialTheme.typography.bodyMedium,
        )
        if (page.note != null) Help(page.note)
        if (page.changes > 0) {
            val description = tr("Réglages modifiés : {0}", page.changes)
            Text(
                "${page.changes}",
                Modifier.background(colors.primary, CircleShape).widthIn(min = 22.dp).padding(horizontal = 6.dp, vertical = 2.dp)
                    .semantics { contentDescription = description },
                color = colors.onPrimary, textAlign = TextAlign.Center, style = MaterialTheme.typography.labelMedium,
            )
        }
    }
}

@Composable
private fun NumberRow(option: TranslationOption, saved: String, range: IntRange, onSave: (String) -> Unit) {
    var text by remember(saved) { mutableStateOf(saved) }
    val number = text.toIntOrNull()?.takeIf { it in range }
    val save = { if (number != null) onSave("$number") }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Label(option.label, option.officialName)
            if (number != null) Help(option.help) else Text(
                tr("Entre {0} et {1}.", range.first, range.last), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall,
            )
        }
        Field(
            text, { written -> text = written.filter { it in '0'..'9' } }, Modifier.width(112.dp).semantics { contentDescription = option.label },
            keyboard = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done), onDone = save,
        )
        if (number != null && text != saved) ActionButton("OK", save, isMain = true)
    }
}

@Composable
private fun OptionLine(option: TranslationOption, custom: CustomTranslation, change: (Map<String, JsonElement?>) -> Unit) {
    val value = custom.value(option)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            if (option.isSwitch) {
                SwitchRow(option.label, value == "1", { change(custom.with(option, if (it) "1" else "0")) }, option.help, option.officialName)
            } else if (option.range != null) {
                NumberRow(option, value, option.range) { change(custom.with(option, it)) }
            } else {
                PickRow(option.label, option.help, option.values, value, { change(custom.with(option, it)) }, isValueApart = true, officialName = option.officialName)
            }
        }
        if (custom.isChanged(option)) ActionButton(tr("Auto"), { change(custom.with(option, null)) })
    }
}
