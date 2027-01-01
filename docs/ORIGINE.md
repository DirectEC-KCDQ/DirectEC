# 🗓️ Origine de Direct’EC

SpetNaz971 a conçu Direct’EC dans la continuité de GameHubLite Plus. Le [premier README](https://github.com/DirectEC-KCDQ/DirectEC/blob/ef3f04da48bf7f20b8afa4fbe7e085194ec74ea4/README.md) décrit déjà son objectif. Il s’agit d’associer une couche d’exécution ARM64EC à un compositeur sans copie sur Android, sans accès root.

## Création et visibilité du dépôt

| Date et heure UTC | Élément vérifiable |
| --- | --- |
| 18 décembre 2026 à 18:28:38 | Le champ `created_at` des [métadonnées GitHub du dépôt nº 1502414262](https://api.github.com/repositories/1502414262) date la création de DirectEC. |
| 18 décembre à 18:28:40 | GitHub a vérifié la signature du [premier commit](https://github.com/DirectEC-KCDQ/DirectEC/commit/ef3f04da48bf7f20b8afa4fbe7e085194ec74ea4). Voir le champ `commit.verification.verified_at` de la [réponse de l’API](https://api.github.com/repos/DirectEC-KCDQ/DirectEC/commits/ef3f04da48bf7f20b8afa4fbe7e085194ec74ea4). |
| 22 décembre à 11:13:26 | La [décision technique nº 2](https://github.com/DirectEC-KCDQ/DirectEC/blob/d85c964c16e69de2b45d3ffda7f3452ec2586884/docs/adr/0002-code-scanning-on-a-private-repository.md) décrit un dépôt privé. [GitHub a ignoré l’analyse CodeQL](https://github.com/DirectEC-KCDQ/DirectEC/actions/runs/51043002244), conformément à la [condition du workflow](https://github.com/DirectEC-KCDQ/DirectEC/blob/d85c964c16e69de2b45d3ffda7f3452ec2586884/.github/workflows/codeql.yml#L20). |
| 22 décembre à 11:16:17 et 23 décembre à 09:45:22 | Les analyses [du 22](https://github.com/DirectEC-KCDQ/DirectEC/actions/runs/51043554793) et [du 23](https://github.com/DirectEC-KCDQ/DirectEC/actions/runs/51301267973) ont abouti. La condition réservait ces analyses aux dépôts publics. |
| 28 décembre à 21:20:55 | Lors du relevé de l’API GitHub, les champs `private` et `visibility` indiquaient respectivement `true` et `private`. |

SpetNaz971 déclare avoir créé le dépôt en privé. Les champs de visibilité de GitHub décrivent l’état du dépôt au moment de la consultation. Ils ne certifient pas sa visibilité à la seconde de sa création. Les analyses CodeQL montrent que la visibilité a changé par la suite.

<details>
<summary>Extrait des métadonnées GitHub du 28 décembre 2026 à 21:20:55 UTC</summary>

```json
{
  "id": 1502414262,
  "full_name": "DirectEC-KCDQ/DirectEC",
  "created_at": "2026-12-18T18:28:38Z",
  "private": true,
  "visibility": "private"
}
```

[Consulter les métadonnées actuelles sur GitHub](https://api.github.com/repos/DirectEC-KCDQ/DirectEC). L’accès à l’API exige une authentification tant que le dépôt est privé.

</details>

## Les trois composantes du projet

Les dates ci-dessous correspondent aux premiers commits des répertoires concernés dans Direct’EC. Les travaux antérieurs et les contributions de tiers sont détaillés dans les [crédits](../README.md#droits).

- **22 décembre** · [Direct Shader Delivery](https://github.com/DirectEC-KCDQ/DirectEC/commit/bba83600844f70166ac258accbc742b05a339054) enregistre et rejoue les pipelines graphiques.
- **23 décembre** · [Direct’Doctor](https://github.com/DirectEC-KCDQ/DirectEC/commit/c6174b93919a14dcb1c94f757485e05c24132ff8) aide à diagnostiquer les échecs de lancement. SpetNaz971 a développé cet outil et crédite zaxalsnhddjd-star pour l’idée initiale.
- **23 décembre** · [Direct’EC Cores](https://github.com/DirectEC-KCDQ/DirectEC/commit/040e47792018d529bb4dfd3a4b99cdeb862289d9) reprend Nano Engine et Pico Engine de GHLP Cores. La [décision technique nº 10](adr/0010-directec-cores.md) décrit leur intégration.

## Ce que montre la comparaison avec DirectGames

Les [métadonnées de DirectGames](https://api.github.com/repos/The412Banner/DirectGames) indiquent une création le 23 décembre 2026 à 17:28:38 UTC et `fork: false` au relevé du 28 décembre. Le dépôt DirectEC existait donc avant celui de DirectGames. Cette chronologie ne date pas la conception de chaque fonction et ne démontre ni un accès aux sources par un tiers ni la reprise des deux moteurs propriétaires.
