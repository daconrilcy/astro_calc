Avancée — La correction 1 rétablit les contrôles Swiss de la base.
Blocage — Aucun finding ouvert. Revue indépendante CLEAN après correction 1 sur l’arbre 20cc1df6.
Décision — Exclure la mémorisation des chemins, même pendant une session.

# Fenêtres natales · Revue du calcul

Revue initiale de l’arbre 97b7c959 sur e5a65fc. Le relecteur a relevé le défaut de contrôle de source R1, les tailles R2 et R3, la documentation R4 et la resynchronisation R5.

Sous Linux, une copie de recette instrumentée a calculé la Lune, supprimé son fichier en gardant la session native ouverte puis redemandé la position. La variante avec cache acceptait la seconde lecture. Le rétablissement du code natif initial la refuse. Le calcul parallèle sur 128 secondes donne le même résultat que le calcul séquentiel avec ou sans lieu, pour les deux produits. En recette HTTP, la version de base puis la correction ont partagé les mêmes données et justificatifs de reprise pour chaque produit. La fenêtre terminée de 901 secondes est restituée à l’identique et celle confirmée à 900 aboutit au même résultat.

Les tests de progression, de stockage, de sources et le banc de comparaison sont décrits dans [la réalisation](../../BASIC_PAYLOAD_IMPLEMENTATION.md).
