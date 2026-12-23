// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.InstallState
import io.github.spetnaz971.directec.data.componentKinds

val InstallState?.isBusy: Boolean get() = this is InstallState.Downloading || this is InstallState.Installing

@Composable
fun InstallProgress(name: String, state: InstallState) {
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        when (state) {
            is InstallState.Downloading -> {
                Text(tr("{0} : {1} sur {2}", tr(name), readableSize(state.bytes), readableSize(state.total)))
                LinearProgressIndicator({ state.bytes.toFloat() / state.total }, Modifier.fillMaxWidth())
            }
            InstallState.Installing -> {
                Text(tr("{0} : installation…", tr(name)))
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
            is InstallState.Failed -> Text("$name : ${state.message}", color = MaterialTheme.colorScheme.error)
        }
    }
}

@Composable
fun ComponentsScreen(model: AppModel) {
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val states by model.setup.states.collectAsStateWithLifecycle()
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val missing = missingComponents(model)
    // Packages have no media type of their own.
    val picker = rememberLauncherForActivityResult(OpenDocument()) { it?.let(model::importComponent) }
    var removed by remember { mutableStateOf<Component?>(null) }
    val published by model.setup.catalog.collectAsStateWithLifecycle()
    val catalog = published.components.filter { entry ->
        hardware?.let { entry.suits(it.gpu) } == true && installed?.none { it.id == entry.id } == true &&
            missing?.none { it.entry?.id == entry.id } == true
    }
    val known = published.components.map { it.id }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            ScreenTitle(tr("Composants"), onBack = null) {
                ActionButton(tr("Importer"), { picker.launch(arrayOf("*/*")) }, Modifier.tip(Tip.Components), icon = R.drawable.ic_add)
            }
            Help(tr("Fichiers acceptés : .wcp, .zip (AdrenoTools), .so pour un pilote graphique, et les archives officielles de DXVK, VKD3D-Proton et D7VK."))
        }
        if (!missing.isNullOrEmpty()) item { SetupPanel(model, missing) }
        items(states.entries.filter { it.key !in known }, key = { "file-${it.key}" }) { (name, state) ->
            Panel(Modifier.fillMaxWidth()) {
                InstallProgress(name, state)
                if (state is InstallState.Failed) ActionButton(tr("Fermer"), { model.setup.dismiss(name) })
            }
        }
        for ((kind, title) in componentKinds) {
            val components = installed?.filter { it.kind == kind }.orEmpty()
            val available = catalog.filter { it.kind == kind }
            if (components.isEmpty() && available.isEmpty()) continue
            item(key = kind) {
                Panel(Modifier.fillMaxWidth(), title) {
                    for (component in components) {
                        InstalledRow(component, canRemove = kind != "runtime-libs") { removed = component }
                    }
                    for (entry in available) {
                        val state = states[entry.id]
                        Line(tr(entry.name), tr("{0} · licence {1}", readableSize(entry.bytes), entry.license)) {
                            if (!state.isBusy) ActionButton(tr("Installer"), { model.install(listOf(entry)) })
                        }
                        entry.note?.let { Help(tr(it)) }
                        state?.let { InstallProgress(entry.name, it) }
                    }
                }
            }
        }
    }

    removed?.let { component ->
        AlertDialog(
            onDismissRequest = { removed = null },
            title = { Text(tr("Supprimer {0} ?", tr(component.version))) },
            text = { Text(tr("Les jeux qui l'utilisent demanderont une autre version.")) },
            confirmButton = {
                ActionButton(tr("Supprimer"), {
                    model.remove(component)
                    removed = null
                }, isMain = true)
            },
            dismissButton = { ActionButton(tr("Annuler"), { removed = null }) },
        )
    }
}

@Composable
private fun InstalledRow(component: Component, canRemove: Boolean, onRemove: () -> Unit) {
    val origin = if (component.imported) tr("importé") else tr("installé")
    Line(tr(component.version), "$origin · ${readableSize(component.unpackedBytes)}") {
        if (canRemove) IconAction(R.drawable.ic_delete, tr("Supprimer {0}", tr(component.version)), onRemove)
    }
}

@Composable
fun Line(title: String, detail: String, action: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Help(detail)
        }
        action()
    }
}
