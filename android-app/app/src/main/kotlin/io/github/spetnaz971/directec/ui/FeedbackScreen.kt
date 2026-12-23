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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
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

/** Tells the makers of DirectEC about a problem, through the issues of its project on GitHub. */
@Composable
fun FeedbackScreen(model: AppModel) {
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val probe by produceState<Probe?>(null) { value = model.probe() }
    val links = LocalUriHandler.current
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    var contact by rememberSaveable { mutableStateOf("") }
    var description by rememberSaveable { mutableStateOf("") }
    var tellsDevice by rememberSaveable { mutableStateOf(true) }
    var isCopied by remember { mutableStateOf(false) }
    val captures = remember { mutableStateListOf<Capture>() }
    val pick = rememberLauncherForActivityResult(PickMultipleVisualMedia(MOST_CAPTURES)) { pictures ->
        for (picture in pictures) model.importCapture(picture) { if (captures.size < MOST_CAPTURES) captures += it }
    }
    val report = hardware?.let { known -> probe?.let { deviceReport(known, it) } }
    val feedback = Feedback(contact, description, report.takeIf { tellsDevice }, captures.size)
    val isReady = description.isNotBlank()
    Column(
        Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(screenPadding),
        Arrangement.spacedBy(16.dp),
    ) {
        ScreenTitle(tr("Aide"), model::back)
        Panel(Modifier.fillMaxWidth(), tr("Commentaires")) {
            OutlinedTextField(
                contact, { contact = it }, Modifier.fillMaxWidth(),
                label = { Text(tr("Coordonnées (facultatif)")) }, singleLine = true,
            )
            Help(tr("Le message sera public : un pseudo suffit. N'écris ni adresse, ni téléphone, ni mot de passe."))
            OutlinedTextField(
                description, {
                    description = it
                    isCopied = false
                },
                Modifier.fillMaxWidth(), label = { Text(tr("Description du problème")) }, minLines = 4,
            )
            Help(tr("Quel jeu, que s'est-il passé, et à quel moment ?"))
            SwitchRow(
                tr("Joindre les infos de l'appareil"), tellsDevice, { tellsDevice = it },
                tr("Modèle, version d'Android, pilote graphique et compatibilité DirectX. Rien qui t'identifie."),
            )
            if (captures.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    for ((index, capture) in captures.withIndex()) {
                        Image(capture.preview, tr("Capture {0}", index + 1), Modifier.height(96.dp).clip(MaterialTheme.shapes.small))
                    }
                }
                Help(tr("Copiées dans l'album « DirectEC », sans la position ni les données de l'appareil photo. Joins-les dans la page GitHub : elle ne peut pas les recevoir d'ici."))
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton(
                    tr("Ajouter une capture"), { pick.launch(PickVisualMediaRequest(ImageOnly)) },
                    isEnabled = captures.size < MOST_CAPTURES,
                )
                ActionButton(if (isCopied) tr("Message copié") else tr("Copier le message"), {
                    scope.launch {
                        clipboard.setClipEntry(ClipEntry(ClipData.newPlainText("DirectEC", feedback.text)))
                        isCopied = true
                    }
                }, isEnabled = isReady)
                ActionButton(tr("Continuer sur GitHub"), { links.openUri(feedback.address) }, isMain = true, isEnabled = isReady)
            }
            Help(tr("Ton navigateur ouvre la page des problèmes de DirectEC, déjà remplie. Rien n'est publié avant que tu ne l'envoies, avec ton compte GitHub."))
        }
        Panel(Modifier.fillMaxWidth(), tr("Comprendre un problème")) {
            LinkRow(tr("Journal Direct Debug"), tr("Ce qui s'est passé pendant la dernière partie"), { model.open(Screen.Log) })
            LinkRow(tr("Revoir les info-bulles"), tr("Le guide du premier lancement"), {
                model.preferences.changeSeenTips(emptySet())
                model.open(Screen.Main(Tab.Games))
            })
        }
    }
}
