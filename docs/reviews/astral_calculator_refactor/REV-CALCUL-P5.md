Avancée — Les quatre constats de P5 sont fermés.
Blocage — Aucun sur la révision relue.
Décision — Conserver les mesures brutes identiques dans les deux lecteurs.

# Revue P5 · Conservation et reprise

Statut: closed

Aucun finding ouvert

Base `6421479`. Le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
présente le changement de précision et les bases de recette.
La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P5.md)
décrit la répartition des responsabilités.

Les témoins de migration vérifient le maintien des anciens résultats,
la liaison du catalogue, les contraintes d’ordre et la reprise après
erreur. La modification d’une ligne existante doit être détectée même
si le nombre de lignes reste inchangé.

### Revue initiale

Sur l’arbre `bbb9ae3254e73f8acf04d61e2c8c595cb83fa044`, la revue
indépendante relève trois écarts bloquants et un écart important.

| Constat | Risque | Critère de fermeture |
|---|---|---|
| R1 · Bloquant | L’horoscope historique accepte l’ID d’un calcul candidat sans vérifier sa portée ni ses sources. | Isoler les deux lecteurs et vérifier le refus dans chaque sens. |
| R2 · Bloquant | Un thème incomplet peut être validé avant sa projection puis servi par ID. | Refuser un aspect absent avant toute écriture durable et une incohérence à comptes constants lors de la relecture. |
| R3 · Bloquant | La domification effective peut changer sous le même ID. | Vérifier les définitions de maisons, de coordonnées et de zodiaque et refuser les résultats devenus incompatibles. |
| R4 · Important | Les effets ajoutés par la projection modifient les faits renvoyés au premier lecteur. | Rendre les mêmes faits ordonnés aux deux lecteurs et conserver l’intensité dans le signal. |

### Nouvelle revue après la première correction

Verdict indépendant CLEAN sur `5fd0e1a0f37b1e92a591ce897f3d036da221e488`.
R1 est fermé par les contrôles croisés de lecture. R2 est fermé par le
refus avant commit et la validation à la relecture. R3 est fermé par le
contrôle des définitions effectives, testé séparément sur trois tables.
R4 est fermé par l’égalité des faits sur C et E avec vérification du signal
projeté dans les deux écoles. Les 21 tests de V08 passent sur Windows
et Linux. Les contrôles Windows du bloc 16 couvrent 470 tests sans saut.
