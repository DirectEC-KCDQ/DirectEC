// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import java.io.IOException

/** Explains an error to the player, with what to do about it. */
fun messageOf(error: Throwable): String = when (error) {
    is CoreException -> messageOf(error.failure)
    is IOException -> "Connexion impossible ou interrompue. Vérifie le réseau, puis réessaie."
    else -> "Erreur inattendue : ${error.message ?: error::class.simpleName}"
}

fun messageOf(failure: Failure): String = when (failure.code) {
    "not-found" -> "Fichier introuvable. A-t-il été déplacé ou supprimé ?"
    "permission-denied" -> "Accès refusé. Autorise DirectEC à lire ce dossier, ou copie le jeu dans DirectEC."
    "storage-full" -> "Plus assez de place. Libère de l'espace, puis réessaie."
    "unknown-format" -> "Format non reconnu. DirectEC accepte les fichiers .wcp, .zip, .tar.gz, .tar.xz, .tar.zst, .so, et les installeurs DirectX et Visual C++ de Microsoft."
    "unsafe-archive" -> "Archive refusée : elle essaie d'écrire en dehors de son dossier."
    "archive-too-large" -> "Archive refusée : son contenu est anormalement gros."
    "hash-mismatch" -> "Fichier incomplet ou modifié : son empreinte ne correspond pas. Réessaie le téléchargement."
    "bad-package" -> "Ce paquet est incomplet ou mal décrit."
    "wine-without-wayland" -> "Cette version de Windows (Proton) ne sait afficher que par X11. DirectEC a besoin d'une version avec Wayland."
    "unsupported-component" -> "Ce type de composant n'est pas pris en charge."
    "not-installed" -> "Ce composant n'est plus installé."
    "missing-component" -> "Il manque un composant pour lancer ce jeu. Ouvre « Composants » pour l'installer."
    "not-a-program" -> "Ce fichier n'est pas un programme Windows."
    "damaged-save" -> "Cette copie est abîmée. Rien n'a été changé : choisis-en une autre."
    "bad-save-archive" -> "Ce fichier ne contient pas de sauvegardes exportées par DirectEC."
    "nothing-to-share" -> "Rien à partager pour l'instant : joue d'abord une partie avec ce jeu."
    "bad-signature" -> "Shaders refusés : ils ne portent pas la signature de la bibliothèque DirectEC. Rien n'a été installé."
    "bad-shaders" -> "Shaders refusés : le fichier est abîmé ou incomplet. Rien n'a été installé."
    "cancelled" -> "Opération annulée."
    "start-failed" -> "Le jeu n'a pas pu démarrer. Le journal Direct Debug donne la raison."
    "windows-failed" -> "Windows n'a pas démarré. Le journal Direct Debug donne la raison."
    "already-running" -> "Un jeu est déjà lancé. Ferme-le avant d'en lancer un autre."
    "no-window" -> "L'écran du jeu n'est plus disponible. Relance le jeu."
    else -> "Erreur interne (${failure.code}) : ${failure.detail}"
}
