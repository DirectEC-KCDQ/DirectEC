// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import java.io.IOException

fun messageOf(error: Throwable): String = when (error) {
    is CoreException -> messageOf(error.failure)
    is IOException -> tr("Connexion impossible ou interrompue. Vérifie le réseau, puis réessaie.")
    else -> tr("Erreur inattendue : {0}", error.message ?: error::class.simpleName)
}

fun messageOf(failure: Failure): String = when (failure.code) {
    "not-found" -> tr("Fichier introuvable. A-t-il été déplacé ou supprimé ?")
    "permission-denied" -> tr("Accès refusé. Autorise DirectEC à lire ce dossier, ou copie le jeu dans DirectEC.")
    "file-too-large" -> tr("Ce disque refuse les fichiers de plus de 4 Go. Formate-le en exFAT, puis réessaie.")
    "disk-away" -> tr("Le disque de ce jeu n'est pas branché. Rebranche-le, puis réessaie.")
    "storage-full" -> tr("Plus assez de place. Libère de l'espace, puis réessaie.")
    "unknown-format" -> tr("Format non reconnu. DirectEC accepte les fichiers .zip, .wcp, .7z, .tar.gz, .tar.xz, .tar.zst, .so, et les installeurs DirectX et Visual C++ de Microsoft.")
    "unsafe-archive" -> tr("Archive refusée : elle essaie d'écrire en dehors de son dossier.")
    "archive-too-large" -> tr("Archive refusée : son contenu est anormalement gros.")
    "hash-mismatch" -> tr("Fichier incomplet ou modifié : son empreinte ne correspond pas. Réessaie le téléchargement.")
    "bad-package" -> tr("Ce paquet est incomplet ou mal décrit.")
    "wine-without-wayland" -> tr("Version de Proton incompatible : la prise en charge de Wayland est requise.")
    "unsupported-component" -> tr("Ce type de composant n'est pas pris en charge.")
    "not-installed" -> tr("Ce composant n'est plus installé.")
    "missing-component" -> tr("Il manque un composant pour lancer ce jeu. Ouvre « Composants » pour l'installer.")
    "not-a-program" -> tr("Ce fichier n'est pas un programme Windows.")
    "damaged-save" -> tr("Copie endommagée. Aucune modification effectuée : choisis-en une autre.")
    "bad-save-archive" -> tr("Ce fichier ne contient pas de sauvegardes exportées par DirectEC.")
    "nothing-to-share" -> tr("Aucun shader à partager. Lance d'abord ce jeu.")
    "bad-signature" -> tr("Shaders refusés : signature non valide. Rien n'a été installé.")
    "shaders-in-use" -> tr("Shaders en cours d'utilisation. Ferme le jeu, puis réessaie.")
    "game-running" -> tr("Ferme le jeu en cours pour utiliser Direct'Doctor.")
    "bad-shaders" -> tr("Shaders refusés : fichier endommagé ou incomplet. Rien n'a été installé.")
    "cancelled" -> tr("Opération annulée.")
    "start-failed" -> tr("Échec du démarrage du jeu. Détails dans le journal Direct Debug.")
    "windows-failed" -> tr("Échec du démarrage de Windows. Détails dans le journal Direct Debug.")
    "already-running" -> tr("Un jeu est déjà lancé. Ferme-le avant d'en lancer un autre.")
    "no-window" -> tr("L'écran du jeu n'est plus disponible. Relance le jeu.")
    "offline" -> tr("Connexion impossible ou interrompue. Vérifie le réseau, puis réessaie.")
    "wrong-password" -> tr("Nom de compte ou mot de passe incorrect.")
    "wrong-code" -> tr("Code incorrect ou expiré. Saisis le plus récent.")
    "too-many-tries" -> tr("Trop d'essais. Attends quelques minutes, puis réessaie.")
    "sign-in-expired" -> tr("Connexion expirée. Connecte-toi de nouveau.")
    "signed-in-elsewhere" -> tr("Ce compte est utilisé sur un autre appareil. Réessaie plus tard.")
    "epic-refused" -> tr("Refusé par Epic Games. Vérifie que ce jeu appartient à ton compte.")
    "epic-asks" -> tr("Epic Games demande une action sur ton compte. Ouvre epicgames.com, puis réessaie.")
    "steam-refused" -> tr("Refusé par Steam. Vérifie que ce jeu appartient à ton compte.")
    "steam-game-missing" -> tr("Ce jeu n'est plus installé. Télécharge-le de nouveau dans Plateformes.")
    "steam-offline-first" -> tr("Hors ligne impossible pour l'instant. Lance d'abord ce jeu une fois avec Internet.")
    "big-picture-closed" -> tr("Big Picture s'est fermé. Ouvre-le de nouveau.")
    "steam-missing" -> tr("Installe d'abord Steam pour jouer aux jeux de ton compte.")
    "store-changed" -> tr("Réponse inattendue de la boutique. Mets DirectEC à jour.")
    "damaged-download" -> tr("Fichiers reçus endommagés. Relance le téléchargement : il reprend où il s'est arrêté.")
    "io" -> tr("Lecture ou écriture impossible. Vérifie l'espace libre, puis réessaie.")
    else -> tr("Erreur interne ({0}) : {1}", failure.code, failure.detail)
}
