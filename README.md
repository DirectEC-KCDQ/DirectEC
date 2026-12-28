<p align="center"><b>Français</b> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Tes jeux PC, dans ta main : Windows sur Android, sans root, sans compte, sans pisteur.">
</picture>

<h1 align="center">Direct’EC</h1>
<p align="center"><strong>Vos jeux PC sur Android, sans root.</strong><br>Une bibliothèque, des profils par jeu et un diagnostic intégré.</p>
<p align="center">
  <img alt="Version 3.1.3" src="https://img.shields.io/badge/Direct'EC-3.1.3-2563eb?style=for-the-badge">
  <img alt="Android 14 et plus recommandé" src="https://img.shields.io/badge/Android-14%2B-15803d?style=for-the-badge">
  <img alt="ARM64" src="https://img.shields.io/badge/CPU-ARM64-6d28d9?style=for-the-badge">
  <img alt="Sans root" src="https://img.shields.io/badge/Root-Non_requis-0f766e?style=for-the-badge">
</p>

<p align="center"><a href="#debut">Prise en main</a> · <a href="#editions">APK</a> · <a href="#moteurs">Moteurs</a> · <a href="#materiel">Configuration</a> · <a href="#dev">Développement</a> · <a href="#droits">Licences et crédits</a></p>

---

<a id="debut"></a>
## 🧭 Premiers pas

**Direct’EC s’inscrit dans la continuité de [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus).** Le projet de SpetNaz971 associe une couche d’exécution ARM64EC à un compositeur qui présente directement les images du jeu sur Android.

1. Choisissez l’édition **Original** pour une installation standard. Vérifiez la signature et l’empreinte de l’APK avant de l’installer.
2. Ouvrez **Composants** pour installer les couches de compatibilité requises. Une archive locale compatible peut aussi être importée. Les téléchargements privés nécessitent un accès au dépôt des composants.
3. Ajoutez un jeu que vous possédez, lancez-le avec son profil par défaut et consultez **Direct’Doctor** en cas d’échec.

> [!IMPORTANT]
> L’APK ne contient ni Windows ni jeux. Les pilotes et composants téléchargés ont leurs propres conditions. Avant de mettre à jour, sauvegardez vos données. Vérifiez les règles des éditeurs avant de jouer en ligne.

<a id="editions"></a>
## 📦 Éditions Android

Retrouvez les [notes de version et les archives sources](https://github.com/DirectEC-KCDQ/DirectEC/releases/tag/v3.1.3) et comparez le SHA-256 du fichier téléchargé avec [les empreintes de la version 3.1.3](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/SHA256SUMS.txt).

| Édition | Identifiant Android | Usage |
| --- | --- | --- |
| [**Original**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-Original.apk) | `com.direct.EC` | Installation standard et mises à jour de Direct’EC |
| [**REDMAGIC**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-REDMAGIC.apk) | `com.miHoYo.Yuanshen` | Variante de compatibilité pour essais sur appareil dédié |
| [**AnTuTu**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-AnTuTu.apk) | `com.antutu.ABenchMark` | Variante de compatibilité pour essais sur appareil dédié |

> [!WARNING]
> Les deux variantes utilisent des identifiants également employés par des applications tierces. Elles ne sont ni affiliées à ces éditeurs ni destinées à remplacer leurs applications. En cas de conflit, choisissez Original. Ne désinstallez pas une application existante pour forcer l’installation. Chaque identifiant possède ses propres données et mises à jour.

<a id="moteurs"></a>
## ⚙️ Du lancement à l’image

| Fonction | Rôle |
| --- | --- |
| 🧠 [Direct’EC Cores](docs/adr/0010-directec-cores.md) | Nano suit les temps de calcul dans le jeu. Pico ajuste la cadence et la charge graphique de la session. |
| 🎨 [Direct Shader Delivery](docs/DSD.md) | Enregistre les pipelines rencontrés et prépare les shaders compatibles avant la prochaine partie. |
| 🎞️ Opti’FrameGen | Génère des images intermédiaires suivant le matériel et le profil sélectionné. |
| 🩺 Direct’Doctor | Analyse les journaux de lancement et aide à identifier la cause d’un échec. |
| 🔒 [Confidentialité](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md) | Aucun compte Direct’EC requis. Les boutiques peuvent demander leur propre authentification. |

<a id="materiel"></a>
## 📱 Configuration et compatibilité

Le projet est en développement. *Devil May Cry 4 Special Edition* a été lancé sur un REDMAGIC 11 Pro. Le [journal des essais](docs/STATUS.md) distingue les résultats sur téléphone, les tests automatisés et les essais sur banc.

<details open>
<summary><strong>Repères matériels pour jouer</strong></summary>

| | Minimum | Recommandé |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Mémoire | 12 Go LPDDR5 | 16 Go LPDDR5X |
| Stockage | UFS 3.1 | UFS 4.0 |
| Refroidissement | ventilateur externe de 20 W | ventilateur externe de 30 W, avec plaque thermique |

Ces repères sont indicatifs. Le modèle testé utilise un Snapdragon 8 Elite Gen 5. Les valeurs Dimensity et Exynos restent à valider sur appareil. Les pilotes Turnip concernent les GPU Adreno. Le minimum technique d’installation de l’APK est Android 12 (API 31). Pour jouer, visez Android 14 ou plus récent.

</details>

<a id="dev"></a>
## 🛠️ Développement et vérification

<details>
<summary><strong>Compiler et tester une copie de travail</strong></summary>

Prévoyez le SDK Android, le NDK, un JDK 21, Python 3.11 ou ultérieur et Rust avec les cibles `aarch64-linux-android` et `x86_64-pc-windows-msvc`. Définissez `ANDROID_HOME` et `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER`.

```sh
bash tools/verify.sh
```

Après la préparation des bibliothèques natives, sélectionnez une édition depuis `android-app`. La valeur par défaut est `original`.

```sh
./gradlew :app:assembleRelease -Pdirectec.package=original
./gradlew :app:assembleRelease -Pdirectec.package=redmagic
./gradlew :app:assembleRelease -Pdirectec.package=antutu
```

Copiez la sortie de chaque compilation avant de lancer la suivante. Sans configuration de signature, la sortie Release reste non signée. Ne publiez jamais de clé ni de fichier de signature.

[Architecture](docs/adr) · [API](docs/API.md) · [Identité visuelle](brand) · [Préparer une distribution](docs/DISTRIBUTION.md)

</details>

<a id="droits"></a>
## 📜 Propriété intellectuelle, crédits et avertissement légal

<details open>
<summary><strong>1. Droits d’auteur et licence de Direct’EC</strong></summary>

**Copyright © 2026 [SpetNaz971](https://github.com/Spetnaz971).**

SpetNaz971 conserve les droits d’auteur sur ses contributions originales à GameHubLite Plus et à Direct’EC, notamment les implémentations, scripts et algorithmes qu’il a écrits pour **GHLP Cores** (Nano et Pico), **Direct’EC Cores** et **Direct Shader Delivery**.

**Tous droits réservés sur Direct’EC Cores et Direct Shader Delivery.** Ces deux modules et leurs fichiers dédiés restent sous [licence propriétaire](LICENSE.proprietary). Sous réserve des droits impératifs, des conditions d’hébergement et des autorisations nécessaires au titre de la LGPL, leur extraction, leur rétro-ingénierie, leur modification, leur reproduction, leur redistribution et leur réutilisation publique ou commerciale nécessitent l’autorisation écrite préalable de SpetNaz971.

**APK officiel** — SpetNaz971 utilise ses propres contributions sous un régime distinct pour distribuer l’application complète. Les droits sur les sources libres restent inchangés. Cette distinction ne donne pas aux tiers le droit de diffuser les moteurs réservés. Voir les [conditions de distribution](docs/DISTRIBUTION.md).

**Partie libre de Direct’EC** — Les autres sources originales sont placées sous la [GNU GPL version 3 uniquement](LICENSE) (`GPL-3.0-only`). La [liste des fichiers réservés](LICENSE.scope) délimite les deux périmètres. Les sources externes, y compris les bibliothèques intégrées et les composants téléchargés, conservent leurs licences d’origine et leurs mentions d’auteur. Cette décision ne change pas la licence des versions antérieures de GameHubLite Plus.

Vous pouvez utiliser, étudier, modifier, copier et redistribuer le code couvert, y compris à des fins commerciales. Si vous redistribuez une version modifiée, conservez les mentions requises, indiquez vos modifications et leurs dates et placez l’ensemble couvert sous la même licence. Si vous distribuez un binaire des seuls composants GPL, donnez accès au code source correspondant, avec les scripts nécessaires à sa construction et à son installation, selon l’article 6 de la GPLv3.

Les contributions à la partie libre sont accueillies sous `GPL-3.0-only`. Leur inclusion dans l’APK officiel nécessite des droits distincts si la GPL seule ne le permet pas. Merci de préciser la provenance et la licence de tout apport tiers.

</details>

<details>
<summary><strong>2. Héritage, crédits et composants tiers</strong></summary>

Direct’EC est un projet gratuit et sans but lucratif. SpetNaz971 n’en tire aucun revenu. Ce choix ne limite pas les droits des autres distributeurs.

- **Héritage** — Direct’EC s’inscrit dans la continuité de [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus), lui-même issu de [GameHub Lite](https://github.com/Producdevity/gamehub-lite). Les contrôleurs Java `WineAdpfController` et `ThermalController` ont précédé le travail en Rust et Zig sur [Direct’EC Cores](directec-core/cores/src/lib.rs).
- **Intégration Epic** — Les recherches et l’implémentation de [l’équipe GameNative](https://github.com/utkarshdalal/GameNative) ont servi de base au travail sur la boutique, l’authentification, les téléchargements et la synchronisation de la bibliothèque dans GameHubLite Plus.
- **Gestionnaire de composants** — La technique de [Bannerhub-ReVanced](https://github.com/The412Banner/bannerhub-revanced) a inspiré le gestionnaire de GameHubLite Plus.
- **Compatibilité BCN** — Merci à l’ingénieur [Lee Gao](https://github.com/leegao/bionic-vulkan-wrapper/) pour ses recherches sur les textures compressées.
- **FSR 4.1.2 Lite et FSR 3.1** — Merci à [Omer Michaelis](https://github.com/michaelisomer-cyber/Winlator-NeuralScale) pour ses recherches sur la mise à l’échelle. Les composants FidelityFX restent soumis aux licences d’AMD.
- **Affichage et performances** — SpetNaz971 a travaillé à partir de la documentation Android de [SurfaceFlinger](https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager?hl=fr) et de l’[ADPF](https://developer.android.com/games/optimize/adpf?hl=fr).
- **Lien technique avec DisplayX** — Direct’EC et [DisplayX de Pipetto-crypto](https://github.com/Pipetto-crypto/DisplayX) abordent une même question technique, la présentation directe des images sur Android. SpetNaz971 précise qu’il n’a jamais consulté le code de DisplayX. Ce rapprochement ne suppose aucune filiation entre les deux implémentations.
- **Direct Shader Delivery** — SpetNaz971 s’est inspiré du concept Advanced Shader Delivery de Microsoft pour concevoir sa propre implémentation.
- **Direct’Doctor** — SpetNaz971 attribue l’idée initiale à [zaxalsnhddjd-star](https://github.com/zaxalsnhddjd-star) à la suite de leurs [échanges autour de GameHub Lite](https://github.com/Producdevity/gamehub-lite/issues/140) pour GameHubLite Plus. Le ticket porte sur une extension Gemini pour les codes de jeu et la traduction. SpetNaz971 a développé l’outil de diagnostic.
- **Émulation et pilotes** — Les droits sur [Wine](https://github.com/wine-mirror/wine), [Proton](https://github.com/ValveSoftware/Proton), [DXVK](https://github.com/doitsujin/dxvk), [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton), [Box64](https://github.com/ptitSeb/box64), [FEXCore](https://github.com/FEX-Emu/FEX) et les pilotes GPU tiers appartiennent à leurs titulaires respectifs. Leurs licences d’origine restent applicables.

Consultez [les mentions et licences tierces](THIRD_PARTY_NOTICES.md) et [les textes de licence](licenses/).

</details>

<details>
<summary><strong>3. Avertissement légal et garanties</strong></summary>

Direct’EC est fourni en l’état, sans garantie dans les limites prévues aux articles 15 et 16 de la GPLv3 et par la loi applicable. Sauvegardez vos données et vérifiez les conditions d’utilisation de vos jeux et services. Les marques citées appartiennent à leurs titulaires. Leur mention n’implique aucune approbation du projet.

Merci d’éviter la collecte automatisée du dépôt et son utilisation pour entraîner des modèles d’IA. Cette demande est facultative et ne constitue pas une condition de licence.

</details>
