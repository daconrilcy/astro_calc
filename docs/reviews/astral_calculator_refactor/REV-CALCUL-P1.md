Avancée — Les quatre tâches de restitution ont été vérifiées.
Blocage — Aucun.
Décision — Le relecteur indépendant a validé P1.

# Revue P1 · Installation, projection et CLI

Statut: closed

**CLEAN** sur `ec7c3e22f9cb527469cfbfb5b4a1db7ef3bcc064` après la quatrième
correction. P1-R02 est clos sur l’image PostgreSQL 18 Alpine du projet.
V01 à V04 ont réussi. V16 totalise 416 réussites sans saut. Aucun finding ouvert.

Base `e87f97a`. Le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
décrit les installations, les relectures et les écarts réservés au lot de persistance.
La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P1.md)
couvre l’appartenance des changements et le budget de chaque tâche.

La revue initiale de l’arbre `c3e1d50d` a ouvert P1-R01 (contrôle des
libellés), P1-R02 (cible des écritures), P1-R03 (drainage des jobs) et
P1-R04 (témoins de projection). Les trois premiers constats sont bloquants,
le quatrième est important. Le suivi détaille les preuves de la première correction.

La revue de `07c6cc3f` a clos P1-R01, P1-R03 et P1-R04. P1-R02 restait
ouvert pour deux commandes de recette et la casse des identifiants. Le
constat bloquant P1-R05 a été ajouté pour le maintien du port PostgreSQL.
La deuxième correction reprend les fichiers Compose actifs et transmet la
cible vérifiée aux commandes de bascule et de restauration des fournisseurs.

La revue de `33233ef8` a clos P1-R05. Les cas de bascule et de restauration
de P1-R02 sont corrigés. Le même constat reste ouvert sur la famille de
l’adresse publiée et les variables de connexion du client dans le conteneur.
La troisième correction isole le client du conteneur et résout le port publié
avant chaque exécution hôte. Le suivi décrit les contrôles d’identité croisés.

Sur `b3c3468c`, la revue confirme ces corrections et conserve P1-R02 ouvert
pour le contrôle de santé du service PostgreSQL. La quatrième correction
fixe le port interne et la destination du contrôle. La recette reprend le
service et le contrôle de santé du fichier Compose versionné.
