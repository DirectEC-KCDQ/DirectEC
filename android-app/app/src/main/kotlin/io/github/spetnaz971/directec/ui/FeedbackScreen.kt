// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.ClipData
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.Probe
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Capture
import io.github.spetnaz971.directec.data.Feedback
import kotlinx.coroutines.launch

private const val MOST_CAPTURES = 4

@Composable
fun FeedbackScreen(model: AppModel) {
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val probe by produceState<Probe?>(null) { value = model.probe() }
    val links = LocalUriHandler.current
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    val contact = rememberTextFieldState()
    val description = rememberTextFieldState()
    var tellsDevice by rememberSaveable { mutableStateOf(true) }
    var copied by remember { mutableStateOf<String?>(null) }
    val captures = remember { mutableStateListOf<Capture>() }
    val pick = rememberLauncherForActivityResult(PickMultipleVisualMedia(MOST_CAPTURES)) { pictures ->
        for (picture in pictures) model.importCapture(picture) { if (captures.size < MOST_CAPTURES) captures += it }
    }
    val report = hardware?.let { known -> probe?.let { deviceReport(known, it) } }
    val feedback = Feedback(contact.content, description.content, report.takeIf { tellsDevice }, captures.size)
    val isReady = description.text.isNotBlank()
    val isCopied = copied == feedback.text
    Column(
        Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(screenPadding),
        Arrangement.spacedBy(16.dp),
    ) {
        ScreenTitle(tr("Aide"), model::back)
        Panel(Modifier.fillMaxWidth(), tr("Commentaires")) {
            Field(contact, Modifier.fillMaxWidth(), tr("Coordonnées (facultatif)"))
            Help(tr("Le message sera public : un pseudo suffit. N'écris ni adresse, ni téléphone, ni mot de passe."))
            Field(description, Modifier.fillMaxWidth(), tr("Description du problème"), minLines = 4)
            Help(tr("Quel jeu, que s'est-il passé, et à quel moment ?"))
            SwitchRow(
                tr("Joindre les infos de l'appareil"), tellsDevice, { tellsDevice = it },
                tr("Modèle, version d'Android, pilote graphique et compatibilité DirectX. Aucune donnée personnelle."),
            )
            if (captures.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    for ((index, capture) in captures.withIndex()) {
                        Image(capture.preview, tr("Capture {0}", index + 1), Modifier.height(96.dp).clip(MaterialTheme.shapes.small))
                    }
                }
                Help(tr("Copiées dans l'album « DirectEC », sans position ni données de l'appareil photo. À joindre ensuite sur la page GitHub."))
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton(
                    tr("Ajouter une capture"), { pick.launch(PickVisualMediaRequest(ImageOnly)) },
                    isEnabled = captures.size < MOST_CAPTURES,
                )
                ActionButton(if (isCopied) tr("Message copié") else tr("Copier le message"), {
                    scope.launch {
                        clipboard.setClipEntry(ClipEntry(ClipData.newPlainText("DirectEC", feedback.text)))
                        copied = feedback.text
                    }
                }, isEnabled = isReady)
                ActionButton(tr("Continuer sur GitHub"), { links.openUri(feedback.address) }, isMain = true, isEnabled = isReady)
            }
            Help(tr("Ouvre un rapport prérempli sur GitHub. Compte GitHub requis. Rien n'est publié sans ta validation."))
        }
        Panel(Modifier.fillMaxWidth(), tr("Comprendre un problème")) {
            LinkRow(tr("Journal Direct Debug"), tr("Détails de la dernière partie"), { model.open(Screen.Log) })
            LinkRow(tr("Revoir les info-bulles"), tr("Le guide du premier lancement"), {
                model.preferences.changeSeenTips(emptySet())
                model.open(Screen.Main(Tab.Games))
            })
            SwitchRow(
                tr("Alertes de plantage"), options.warnsOfProblems, { isOn -> model.preferences.change { it.copy(warnsOfProblems = isOn) } },
                tr("Prévient après une partie si le jeu s'est arrêté sur une erreur."),
            )
        }
    }
}
