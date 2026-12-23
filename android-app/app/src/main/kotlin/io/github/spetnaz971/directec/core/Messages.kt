// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import java.io.IOException

/** Explains an error to the player, with what to do about it. */
fun messageOf(error: Throwable): String = when (error) {
    is CoreException -> messageOf(error.failure)
    is IOException -> tr("Connexion impossible ou interrompue. Vérifie le réseau, puis réessaie.")
    else -> tr("Erreur inattendue : {0}", error.message ?: error::class.simpleName)
}

fun messageOf(failure: Failure): String = when (failure.code) {
    "not-found" -> tr("Fichier introuvable. A-t-il été déplacé ou supprimé ?")
    "permission-denied" -> tr("Accès refusé. Autorise DirectEC à lire ce dossier, ou copie le jeu dans DirectEC.")
    "storage-full" -> tr("Plus assez de place. Libère de l'espace, puis réessaie.")
    "unknown-format" -> tr("Format non reconnu. DirectEC accepte les fichiers .wcp, .zip, .tar.gz, .tar.xz, .tar.zst, .so, et les installeurs DirectX et Visual C++ de Microsoft.")
    "unsafe-archive" -> tr("Archive refusée : elle essaie d'écrire en dehors de son dossier.")
    "archive-too-large" -> tr("Archive refusée : son contenu est anormalement gros.")
    "hash-mismatch" -> tr("Fichier incomplet ou modifié : son empreinte ne correspond pas. Réessaie le téléchargement.")
    "bad-package" -> tr("Ce paquet est incomplet ou mal décrit.")
    "wine-without-wayland" -> tr("Cette version de Windows (Proton) ne sait afficher que par X11. DirectEC a besoin d'une version avec Wayland.")
    "unsupported-component" -> tr("Ce type de composant n'est pas pris en charge.")
    "not-installed" -> tr("Ce composant n'est plus installé.")
    "missing-component" -> tr("Il manque un composant pour lancer ce jeu. Ouvre « Composants » pour l'installer.")
    "not-a-program" -> tr("Ce fichier n'est pas un programme Windows.")
    "damaged-save" -> tr("Cette copie est abîmée. Rien n'a été changé : choisis-en une autre.")
    "bad-save-archive" -> tr("Ce fichier ne contient pas de sauvegardes exportées par DirectEC.")
    "nothing-to-share" -> tr("Rien à partager pour l'instant : joue d'abord une partie avec ce jeu.")
    "bad-signature" -> tr("Shaders refusés : ils ne portent pas la signature de la bibliothèque DirectEC. Rien n'a été installé.")
    "shaders-in-use" -> tr("Ce jeu est en cours et se sert de ses shaders. Réessaie quand il sera fermé.")
    "game-running" -> tr("Un jeu est en cours. Ferme-le d'abord : Direct'Doctor ne travaille jamais pendant une partie.")
    "bad-shaders" -> tr("Shaders refusés : le fichier est abîmé ou incomplet. Rien n'a été installé.")
    "cancelled" -> tr("Opération annulée.")
    "start-failed" -> tr("Le jeu n'a pas pu démarrer. Le journal Direct Debug donne la raison.")
    "windows-failed" -> tr("Windows n'a pas démarré. Le journal Direct Debug donne la raison.")
    "already-running" -> tr("Un jeu est déjà lancé. Ferme-le avant d'en lancer un autre.")
    "no-window" -> tr("L'écran du jeu n'est plus disponible. Relance le jeu.")
    else -> tr("Erreur interne ({0}) : {1}", failure.code, failure.detail)
}
