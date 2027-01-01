Distribution de l’application Android
======================================

Cette notice distingue les droits sur les sources, les conditions d’utilisation du binaire officiel et les vérifications à faire avant une diffusion. Elle n’ajoute aucune condition à la GPL.

Droits et périmètre
-------------------

- Les fichiers originaux de la partie libre sont proposés sous [GPL-3.0-only](../LICENSE). Les utilisateurs peuvent modifier et redistribuer cette partie conformément à la GPL. Aucun accord supplémentaire du titulaire n’est requis pour ces actes.
- Les fichiers réservés de DirectEC Cores et de Direct Shader Delivery sont [énumérés séparément](../LICENSE.scope). Leur consultation ne confère pas d’autorisation générale de modification ou de redistribution. La [licence des deux moteurs](../LICENSE.proprietary) précise les droits d’utilisation des binaires officiels et les exceptions.
- L’auteur utilise ses droits sur ses propres contributions pour produire une édition officielle distincte. Un tiers n’obtient aucune exception de liaison à la GPL. Les contributions reçues sous la seule GPL ne doivent pas entrer dans cette édition si leur licence oblige à mettre l’ensemble sous GPL. Vérifier la provenance et les autorisations à chaque version.
- Le code des deux moteurs est intégré à des bibliothèques natives de l’application. La séparation en dossiers ou en processus ne suffit pas à établir une simple juxtaposition. Voir les [explications de la FSF sur les droits du titulaire](https://www.gnu.org/licenses/gpl-faq.html#DeveloperViolate) et les articles 5 et 6 de la GPL.
- Les droits impératifs de l’utilisateur, notamment ceux de [l’article L122-6-1 du Code de la propriété intellectuelle](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000044365559), et les droits des tiers demeurent applicables.

Bibliothèques d’exécution
-------------------------

Les neuf paquets LGPL sont identifiés dans `third_party/manifests/runtime-libs.json`. La branche LGPL est retenue pour les quatre paquets à double licence. Les versions, les archives et les empreintes des sources se trouvent dans `third_party/manifests/sources.json`. Le jeu d’outils requiert Python 3.11 ou ultérieur.

Depuis la racine du dépôt, ces commandes préparent les sources à remettre avec l’APK et reproduisent la bibliothèque d’exécution à partir des paquets épinglés.

```sh
python tools/pack_sources.py RuntimeLibs-1.0-DirectEC cache RuntimeLibs-1.0-DirectEC-source.tar.gz
python tools/runtime_libs.py build third_party/manifests/runtime-libs.json cache runtime-libs.zip
```

La première archive inclut les sources amont, les recettes et correctifs Termux, les licences et le script d’assemblage. Pour une modification locale, extraire le paquet de recettes Termux, suivre ses instructions de construction pour aarch64 et le paquet visé dans `packages/<nom>/build.sh`. Utiliser l’archive source correspondante dans le répertoire de travail Termux, adapter la recette et les empreintes au changement voulu, puis produire le paquet Debian compatible. Dans une copie locale du manifeste, remplacer le SHA-256 du paquet et placer le paquet modifié dans le cache sous le nom attendu. Relancer la deuxième commande avec le manifeste local. Conserver les noms ELF et l’ABI attendue.

Pour vérifier le remplacement sur une installation de test, substituer `assets/runtime/runtime-libs.zip` dans une copie de l’APK, conserver la compression et l’alignement requis des bibliothèques natives, puis réaligner et signer la copie avec une clé de test. Utiliser un profil de test distinct sans données de production. Une signature différente ne permet pas une mise à jour par-dessus le binaire officiel. Vérifier sur l’appareil que la bibliothèque changée est chargée et fonctionne effectivement. La clé privée officielle n’est pas nécessaire pour signer une installation distincte.

Pour essayer une bibliothèque ARM64 déjà reconstruite, utilisez une copie de votre propre APK et conservez le nom exact de la bibliothèque. L’outil crée un fichier distinct et ne touche pas à la signature de l’original. Les outils Android et une clé de test personnelle sont nécessaires.

```sh
python tools/replace_runtime.py original.apk libgmp.so local-unsigned.apk
zipalign -P 16 -f 4 local-unsigned.apk local-aligned.apk
apksigner sign --ks test.jks --out local-test.apk local-aligned.apk
apksigner verify --verbose local-test.apk
```

Utilisez un appareil de test sur lequel aucune autre installation ne porte le même identifiant. La signature de test n’autorise pas à distribuer les moteurs propriétaires modifiés.

Conditions à vérifier avant diffusion
-------------------------------------

1. Tester et documenter le remplacement réel des bibliothèques sur Android. Si le mécanisme de bibliothèque partagée ne satisfait pas aux exigences de la [LGPL 2.1, article 6](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html) ou de la [LGPL 3, article 4](https://www.gnu.org/licenses/lgpl-3.0.html), fournir les éléments nécessaires à la réédition des liens, à l’installation et au débogage selon la licence applicable, ou retirer le composant. L’archive de sources ne suffit pas à elle seule.
2. Mettre l’archive exacte à disposition des mêmes destinataires, sans supplément et aussi simplement que l’APK. Vérifier le téléchargement sans accès privilégié. Conserver les attributions et les textes complets dans l’application.
3. Vérifier les dépendances effectivement livrées, les polices, les marques, les conditions des boutiques et chaque téléchargement proposé. Contrôler séparément Wine, les composants modifiés et tout composant binaire tiers hébergé. Voir [les mentions tierces](../THIRD_PARTY_NOTICES.md).
4. Compiler depuis la révision retenue, contrôler les conditions et la confidentialité en français, espagnol, portugais, russe et arabe standard, la signature de production, le contenu des archives et les empreintes finales. Conserver ces résultats avec la version diffusée.
