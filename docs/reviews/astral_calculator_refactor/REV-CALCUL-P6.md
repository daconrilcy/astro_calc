Avancée — Les dix constats de la revue de P6 sont levés.
Blocage — Aucun sur le code et les tests relus.
Décision — Exiger un dernier bloc confirmé avant tout résultat.

# Revue P6 · Heures incertaines

Statut: closed

Aucun finding ouvert

Base `9ec45fa`. Voir le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
et la [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P6.md).

La preuve temporelle porte sur les secondes UTC admissibles sans doublon.
Les témoins astronomiques portent sur les variations, les extrema et
la proximité d’une limite pendant la fenêtre. Un résultat définitif
exige un dernier bloc confirmé. Les sorties de progression ne doivent
contenir aucun fait partiel.

### Revue initiale

L’arbre `40b2248` ne satisfait pas encore V09. Les contrôles Windows
réussissent dans 14 cas sur 20. Sur Linux, avant le déplacement du
contrôle d’arrêt, 12 cas sur 20 passent. Les gardes de base des trois
suites imposent des noms différents ou un port local. Les échecs ne
valident aucun comportement applicatif. Le contrôle V02 complet passe.

Le relecteur demande de lier la réservation à la génération inspectée,
de prendre les deux passages des bornes civiles ambiguës, de distinguer
le quota du demandeur de la saturation globale et de rendre les gardes
de recette compatibles. Il demande également de vérifier les séries
restaurées, de respecter l’ordre des refus, de purger en l’absence de
trafic et de rendre les conventions et la reprise explicites.

### Première correction

| Constat | Réponse à vérifier |
|---|---|
| R1 · Génération | Vérifier sous verrou l’identité de la génération déjà inspectée avant la réservation. Refuser une reprise après purge ou remplacement. |
| R2 · Pli horaire | Pour le 3 novembre 2024 à New York, compter 6 300 secondes de 01 h 15 à 02 h 15 civiles. L’heure annoncée est 02 h 00. |
| R3 · Capacité | Répondre 429 à un dépassement individuel et 503 à la saturation globale. |
| R4 · Recette | Comparer le nom déclaré de la base et le schéma courant avant les écritures. Exercer les 200 prises de 900 secondes via HTTP et PostgreSQL. |
| R5 · Couverture | Refuser la relecture d’une série obligatoire tronquée même si le nombre global de secondes est intact. |
| R6 · Conflit | Contrôler le corps et le conflit avant la préparation des dépendances du calcul. |
| R7 · Rétention | Effacer les agrégats puis les marqueurs sur horloge injectée sans nouvelle demande, dans un schéma réservé au scénario. |
| R8 · Restitution | Dater la fenêtre civile, préciser la grille à la seconde et indiquer comment reprendre un POST sans révéler le secret. |

### Relecture de la première correction

Sur `c379041`, la revue clôt R2, R3, R7 et R8. Les gardes de base
de R4 permettent d’exécuter V09 sur les deux plateformes. La mesure
longue doit encore être rattachée à la révision retenue.

R1 reste ouvert après la réservation. Un bloc peut perdre sa génération
avant sa confirmation ou son invalidation. R5 reste ouvert pour les
mesures annoncées disponibles par un état et pour l’intensité d’un
aspect. R6 demande de détecter un changement de moteur ou d’éphémérides
avant toute dépendance susceptible de masquer le conflit de version.
Deux constats supplémentaires concernent le plafond civil introduit dans
le précontrôle au lieu de sa lecture en base (R9) et la distinction des
causes de refus en HTTP (R10).

### Deuxième correction et relecture

Sur `063e7a1`, la comparaison de génération s’applique aussi à la
confirmation et à l’invalidation. Les mesures de position et d’intensité
sont vérifiées sur les périodes où le calcul les déclare disponibles.
Une empreinte interne de l’agrégat protège aussi contre la disparition
simultanée d’une série d’états et de ses mesures. Le pilote compare les
versions du moteur et des fichiers avant la préparation des dépendances.
La limite civile est lue dans le profil. Le relecteur clôt R1, R5, R6 et R9.

R10 reste ouvert pour le refus dû à la saturation du résolveur civil,
encore attribué au catalogue. Le contrôle complémentaire de V09 doit
faire disparaître la source après le dernier échantillon et avant la
confirmation de son bloc. La disparition avant l’entrée de la dernière
requête constitue un cas différent.

### Troisième correction et relecture

Verdict indépendant **CLEAN** sur l’arbre
`1a7fd8288fc68f0f98e6a3240db204d3bbafb884` comparé à `9ec45fa`.
Le résolveur signale une saturation par `WINDOW_SATURATED`. Un échec
de tâche et une référence indisponible ont chacun leur code. Le test
concurrent conserve le permis pendant l’exécution du vrai résolveur.

Le deuxième témoin de perte de source supprime le fichier de recette
après le dernier calcul Swiss et avant la confirmation. Le serveur
renvoie 503 sans résultat. La ligne est invalidée et son agrégat effacé.
Remettre le fichier en place ne permet pas de reprendre cet ancien travail.
Le [bilan de recette](../../BASIC_PAYLOAD_IMPLEMENTATION.md) distingue
les campagnes de régression et d’achèvement sur les deux plateformes.
