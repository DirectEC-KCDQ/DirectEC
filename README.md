<p align="center"><b>Français</b> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Tes jeux PC, dans ta main : Windows sur Android, sans root, sans compte, sans pisteur.">
</picture>

# DirectEC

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

## Licence

Propriétaire, voir [LICENSE](LICENSE). Les composants tiers gardent leurs propres licences,
listées dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
