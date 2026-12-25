Avancée — Les sessions natives, les calculs, la progression et le stockage conservent leurs responsabilités.
Blocage — Aucun finding ouvert. Revue indépendante CLEAN après correction 1 sur l’arbre 20cc1df6.
Décision — Garder la synchronisation dans la surcharge Docker locale.

# Fenêtres natales · Revue des frontières

L’application coordonne les segments et leur fusion. Seul l’adaptateur Swiss active le parallélisme. Le domaine lit les contextes typés sans requête SQL. Le dépôt PostgreSQL déplace les valeurs JSON déjà lues. Les limites de bloc, le digest et l’écriture transactionnelle sont conservés.

Après la revue initiale 97b7c959, l’implémentation Swiss et le test parallèle ont chacun leur module. Le fichier ephemeris.rs et le test HTTP principal restent sous 600 lignes. La [procédure de synchronisation](../../GUIDE_DEBUTANT_DOCKER.md) a été rejouée sur volume isolé. Un changement témoin suivi du retour à la source initiale a donné deux répertoires vérifiés distincts. Le calculateur de recette lit le nouveau répertoire depuis le volume monté en lecture seule.
