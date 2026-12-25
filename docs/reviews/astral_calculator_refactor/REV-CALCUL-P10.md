Avancée — Les dix lots sont validés sur le périmètre du plan.
Blocage — Aucun après la relecture indépendante de la correction 1 de P10.
Décision — Clore la recette et maintenir G4 avant toute diffusion.

# Revue P10 · Qualification intégrée

Statut: closed

Aucun finding ouvert

Verdict indépendant **CLEAN** sur l'arbre `28a7948a` après la
correction 1. R1, R2 et R3 sont fermés. La relecture confirme les
240 comparaisons entre plateformes, les 88 rendus des conjonctions
témoins et les 240 coordonnées de contrôle à ±60 secondes.

Base `34c31fa`. Contrôler les sources de la matrice, les seuils
et les catégories par école, la parité des réponses HTTP, la
répétition du retour et la protection des ID retirés. Voir la
[recette](../../BASIC_PAYLOAD_IMPLEMENTATION.md) et la
[revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P10.md).

## Revue initiale et correction 1

Sur `cdfe2196`, trois constats. Le relecteur a aussi vérifié les
120 lignes JPL et la comparaison interplateforme initiale.

- **R1, bloquant, AC01.** Il manquait la seconde lecture et la
  vérification explicite de la tonalité aux niveaux non experts.
  Le banc compare les deux réponses intégrales à chaque niveau,
  distingue la présence de la conjonction dans les faits et sa
  sélection dans le rendu, et contrôle les trois libellés attendus.
- **R2, important, V15.** La correspondance avec JPL dépendait du
  numéro Swiss de la réponse. Une table témoin lie maintenant le
  code du corps à ses deux identifiants. Les tests négatifs détectent
  les inversions de Neptune et Uranus.
- **R3, important, V15.** Le contrôle initial utilisait les vitesses
  instantanées. Les 240 coordonnées supplémentaires permettent de
  vérifier à ±60 s le signe de variation de la distance à l'aspect.
  La mesure à ±30 s et ±1 s donne les mêmes 778 classifications.

Sur `20aaf4c1`, V15 passe sur les deux plateformes et la validation
indépendante Windows confirme les 240 réponses. V16 donne 517 et
518 tests réussis sans saut. Les commandes et mesures par cas, la
répétition sur une copie de chaque génération et les résultats des
accès aux ID retirés figurent dans la recette liée ci-dessus.
