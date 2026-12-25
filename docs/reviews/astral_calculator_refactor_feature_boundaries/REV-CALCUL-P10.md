Avancée — Les dix lots sont validés sur le périmètre du plan.
Blocage — Aucun après la relecture indépendante de la correction 1 de P10.
Décision — Clore la recette et maintenir G4 avant toute diffusion.

# Revue P10 · Frontières

Statut: closed

Aucun finding ouvert

Verdict indépendant **CLEAN** sur l'arbre `28a7948a` après la
correction 1. R1, R2 et R3 sont fermés. La relecture confirme les
240 comparaisons entre plateformes, les 88 rendus des conjonctions
témoins et les 240 coordonnées de contrôle à ±60 secondes.

Les deux tâches de P10 ont un budget de zéro fichier produit.
L'enregistrement dans `astral_calculator_http/Cargo.toml` concerne
uniquement la cible de test de V15. Les références et les contrôles
d’exactitude restent sous `tests/`. La recette ne doit ni modifier
les seuils du produit ni admettre un résultat incomplet.
Voir la [revue de qualification](../astral_calculator_refactor/REV-CALCUL-P10.md).

## Contrôle de la correction 1

Le delta comprend sept fichiers de tests Rust de 37 à 455 lignes,
un jeu de vecteurs, l'inscription Cargo et quatre documents. Aucune
modification du produit, des images de référence du projet, de la
base canonique ni du schéma de production. Les références externes
sont consommées hors ligne. Les installations de recette, les appels
HTTP locaux et la récupération des vecteurs sont séparés.

Clippy 1.95 au seuil zéro sur le workspace, toutes cibles et options
Swiss et test-utils, donne 103 emplacements sur 102 lignes de ces
sources, sans signature non mesurée. Seul `verify_graph` atteint
16. Il rapproche en une passe les chaînes, terminaisons et liens
d'une même carte de maîtrise afin de comparer les ensembles complets
et leurs doublons. Aucun score supérieur à 20. Les trois corrections
de la [revue de calcul](../astral_calculator_refactor/REV-CALCUL-P10.md)
restent dans le banc numérique, la matrice et la fixture de test.
