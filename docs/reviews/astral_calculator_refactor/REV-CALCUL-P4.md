Avancée — Les témoins de variation sont identifiés pour les deux écoles.
Blocage — Aucun. Les sept constats sont clos.
Décision — Vérifier chaque relation retenue en plus des témoins historiques.

# Revue P4 · Aspects, secteurs et scores

Statut: closed

Aucun finding ouvert

Base `d1cc005`. Le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
décrit les installations, les références et les écarts mesurés avant correction.
La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P4.md)
précise le périmètre des tâches.

Les témoins portent sur 213 relations historiques, 96 maisons dominantes,
64 secteurs du MC et du FC et les 384 maîtrises de maison par école.
Les 38 règles classiques, les contributions angulaires, la recomposition
des sommes et la terminaison des chaînes nécessitent des contrôles distincts.

### Revue initiale

L’arbre `f4990d9f2d07ef922b4635c47cf6394e7de06bde` passe V01
(57 tests de gouvernance), V02 (1), V05 (12), V07 (69) et les six
contrôles du catalogue de projection. Sur Windows, le bloc 16 compte
452 réussites et trois échecs sans test ignoré. Les trois échecs
concernent le contrôle préalable d’une lecture considérée comme actuelle
par les scénarios de `runtime_tests`.

| Constat | Gravité | Risque constaté | Contrôle attendu |
|---|---|---|---|
| P4-R1 | BLOQUANT | Deux écoles partagent le même numéro de version. Les aspects de l’une peuvent alimenter les scores de l’autre. | Refuser les montages croisés dans les deux sens, y compris sans aspect. |
| P4-R2 | BLOQUANT | Sans maisons, les coordonnées peuvent porter un repère non pris en charge. | Refuser chaque identifiant incompatible avant de calculer. |
| P4-R3 | BLOQUANT | Une chaîne et son lien peuvent manquer ensemble. | Comparer les sources uniques à l’ensemble des corps attendus. |
| P4-R4 | BLOQUANT | Une modification des conditions ou des affinités change le résultat à version constante. | Refuser les mutations et la publication d’un ensemble incomplet. |
| P4-R5 | IMPORTANT | L’angularité ignore la proximité d’un angle en maison cadente. | Exercer les deux critères séparés et réunis avec une seule contribution. |
| P4-R6 | IMPORTANT | Des modules de tests ordinaires imposent un chemin explicite. | Employer la résolution standard et rejouer V02 et V07. |
| P4-R7 | BLOQUANT | La lecture témoin déclare quatre angles sans leurs positions. Les tests de rejet peuvent réussir pour une autre raison. | Accepter la lecture avant mutation, vérifier les rejets ciblés puis le bloc 16. |

### Première correction

Sur `a35cf1c29e1089eaeb68daf5f0e3eda5405c0f2d`, le relecteur clôt
P4-R2, R5, R6 et R7. Les repères incompatibles sont refusés avant le
calcul. La proximité d’un angle et la modalité de maison contribuent
ensemble au plus une fois. La résolution des modules est standard.
Les 76 scénarios de lecture passent avec les positions des angles
et leur provenance.

V01, V02, V05, les 71 tests de V07 et les six tests de projection
réussissent. Le bloc 16 compte 457 réussites sur 457 sous Windows.
Trois contrôles restent à compléter.

- P4-R1. Une liste d’aspects d’une autre école, tronquée ou vidée
  peut être associée à des positions de la bonne école.
- P4-R3. Le contrôle des sources a été ajouté, mais les tests négatifs
  partent d’une lecture déjà refusée avant la suppression des liens.
- P4-R4. PostgreSQL refuse les mutations. En mémoire, retirer à la fois
  une condition et son déclencheur laisse encore deux listes concordantes.

### Deuxième correction

L’arbre `d48705e07f47f660ab6ee6ce1d6e4ec174f4c5e8` refuse l’échange
des seuls aspects, la suppression d’une paire, l’effacement de la liste
et la modification des preuves. Une sélection réellement vide reste
acceptée. Le contrôle des chaînes commence par une lecture valide, puis
retire ensemble une chaîne, son lien et ses mentions dans les résumés.
Les apports au calcul des dignités sont vérifiés en totalité par rapport
aux références publiées et les index sont reconstruits.

V01 passe avec 57 tests de gouvernance. V02, V05, V07 et le catalogue
de projection passent avec respectivement 1, 12, 72 et 6 tests.
Le bloc 16 sous Windows réussit avec 458 tests et aucun saut.
Le relecteur clôt P4-R1, R3 et R4. Verdict **CLEAN**.
