<p align="center"><b>Français</b> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Tes jeux PC, dans ta main : Windows sur Android, sans root, sans compte, sans pisteur.">
</picture>

# DirectEC

**Licences du projet** · [Sources libres sous GPLv3 uniquement](LICENSE) · [Deux moteurs propriétaires](LICENSE.proprietary) · [Liste des fichiers réservés](LICENSING.md)

Couche d'exécution ARM64EC et compositeur sans copie pour Android, sans root.

DirectEC est en construction. Un premier jeu du commerce, Devil May Cry 4 Special Edition, tourne
sur un Redmagic 11 Pro. Ce qui existe, comment cela a été vérifié et ce qui manque : tout est dans
[docs/STATUS.md](docs/STATUS.md). Les choix de conception sont dans [docs/adr](docs/adr), l'API publique
dans [docs/API.md](docs/API.md), le logo et ses règles dans [brand](brand). Ces documents techniques
sont en anglais.

Sans compte, sans télémétrie, sans pisteur : voir
[ADR 4](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md).

## Configuration requise

| | Minimum | Recommandé |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Mémoire | 12 Go LPDDR5 | 16 Go LPDDR5X |
| Stockage | UFS 3.1 | UFS 4.0 |
| Refroidissement | ventilateur externe de 20 W | ventilateur externe de 30 W, avec plaque thermique |

En dessous du minimum, le téléphone peut surchauffer. DirectEC n'a été mesuré que sur un Snapdragon 8
Elite Gen 5. Les Dimensity et les Exynos indiqués sont les plus proches dans les tests de vitesse
publics : DirectEC n'y a jamais été essayé, et ses pilotes Turnip ne concernent que les Adreno.

Opti'FrameGen génère des images sur tous ces téléphones en « × 2 » ; « × 3 » utilise le NPU d'un Snapdragon.

## Vérifier une modification

```sh
bash tools/verify.sh
```

Cette commande contrôle les en-têtes de licence, l'absence de secrets, l'API publique, la bibliothèque
de shaders, la mise en forme, les analyses, les tests et l'application Android, jusqu'à l'APK. Il faut :

- Rust avec les cibles `aarch64-linux-android` et `x86_64-pc-windows-msvc`, et
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` qui pointe vers le clang du NDK d'Android ;
- un JDK 21, Python 3, et `ANDROID_HOME` qui pointe vers le SDK d'Android.

## 📜 Propriété intellectuelle, crédits et avertissement légal

<details open>
<summary><strong>1. Droits d’auteur et licence de Direct’EC</strong></summary>

**Copyright © 2026 [SpetNaz971](https://github.com/Spetnaz971).**

SpetNaz971 conserve les droits d’auteur sur ses contributions originales à GameHubLite Plus et à Direct’EC, notamment les implémentations, scripts et algorithmes qu’il a écrits pour **GHLP Cores** (Nano et Pico), **Direct’EC Cores** et **Direct Shader Delivery**.

**Tous droits réservés sur Direct’EC Cores et Direct Shader Delivery.** Ces deux modules et leurs fichiers dédiés restent sous [licence propriétaire](LICENSE.proprietary). Sous réserve des droits impératifs, des conditions d’hébergement et des autorisations nécessaires au titre de la LGPL, leur extraction, leur rétro-ingénierie, leur modification, leur reproduction, leur redistribution et leur réutilisation publique ou commerciale nécessitent l’autorisation écrite préalable de SpetNaz971.

**APK officiel.** SpetNaz971 utilise ses propres contributions sous un régime distinct pour distribuer l’application complète. Les droits sur les sources libres restent inchangés. Cette distinction ne donne pas aux tiers le droit de diffuser les moteurs réservés. Voir les [conditions de distribution](docs/DISTRIBUTION.md).

**Partie libre de Direct’EC.** Les autres sources originales sont placées sous la [GNU GPL version 3 uniquement](LICENSE) (`GPL-3.0-only`). La [liste des fichiers réservés](LICENSING.md) délimite les deux périmètres. Les licences tierces restent applicables. Cette décision ne change pas la licence des versions antérieures de GameHubLite Plus.

Vous pouvez utiliser, étudier, modifier, copier et redistribuer le code couvert, y compris à des fins commerciales. Si vous redistribuez une version modifiée, conservez les mentions requises, indiquez vos modifications et leurs dates et placez l’ensemble couvert sous la même licence. Si vous distribuez un binaire des seuls composants GPL, donnez accès au code source correspondant, avec les scripts nécessaires à sa construction et à son installation, selon l’article 6 de la GPLv3.

Les contributions à la partie libre sont accueillies sous `GPL-3.0-only`. Leur inclusion dans l’APK officiel nécessite des droits distincts si la GPL seule ne le permet pas. Merci de préciser la provenance et la licence de tout apport tiers.

</details>

<details>
<summary><strong>2. Héritage, crédits et composants tiers</strong></summary>

Direct’EC est un projet gratuit et sans but lucratif. SpetNaz971 n’en tire aucun revenu. Ce choix ne limite pas les droits des autres distributeurs.

- **GameHubLite Plus** s’inscrit dans la continuité de [GameHub Lite](https://github.com/Producdevity/gamehub-lite). Ses contrôleurs Java `WineAdpfController` et `ThermalController` ont précédé le travail en Rust et Zig sur GHLP Cores, poursuivi dans [Direct’EC Cores](directec-core/cores/src/lib.rs).
- **Intégration Epic** — Les recherches et l’implémentation de [l’équipe GameNative](https://github.com/utkarshdalal/GameNative) ont servi de base au travail sur la boutique, l’authentification, les téléchargements et la synchronisation de la bibliothèque dans GameHubLite Plus.
- **Gestionnaire de composants** — La technique de [Bannerhub-ReVanced](https://github.com/The412Banner/bannerhub-revanced) a inspiré le gestionnaire de GameHubLite Plus.
- **Compatibilité BCN** — Merci à l’ingénieur [Lee Gao](https://github.com/leegao/bionic-vulkan-wrapper/) pour ses recherches sur les textures compressées.
- **FSR 4.1.2 Lite et FSR 3.1** — Merci à [Omer Michaelis](https://github.com/michaelisomer-cyber/Winlator-NeuralScale) pour ses recherches sur la mise à l’échelle. Les composants FidelityFX restent soumis aux licences d’AMD.
- **Affichage et performances** — Les références sont la documentation Android de [SurfaceFlinger](https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager?hl=fr) et de l’[ADPF](https://developer.android.com/games/optimize/adpf?hl=fr), ainsi que [DisplayX de Pipetto-crypto](https://github.com/Pipetto-crypto/DisplayX) pour la présentation directe des images.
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
