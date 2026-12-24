Avancée — Les témoins de date, de source et de position sont établis.
Blocage — Aucun. Les six constats sont clos.
Décision — Exiger la concordance des catégories au passage de 0°.

# Revue P3 · Mesures astronomiques

Statut: closed

Aucun finding ouvert

Base `b7cbf36`. Le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
décrit les cas observés sur cette version et les recettes des deux plateformes.
La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P3.md)
précise le périmètre des trois tâches.

Le premier calcul et la relecture d’un résultat déjà en base doivent tous
deux refuser l’absence d’un fichier requis. La disparition d’un fichier
inutile au calcul de B doit laisser ses dix corps disponibles. La mesure du
passage du Soleil en Bélier doit distinguer les secondes 24 et 25 en UTC.

### Revue initiale

L’arbre `9b12fd66275756917888b2cb99da1524a8049468` passe V01, les
26 tests V06 sous Windows et Bookworm et le bloc 16 sous Windows avec
437 tests. Le test du routeur réussit aussi sous Bookworm.
Le relecteur conserve quatre constats.

| Constat | Gravité | Risque constaté | Contrôle attendu |
|---|---|---|---|
| P3-R1 | BLOQUANT | La sonde de maisons pourrait transmettre G ou g à une fonction attendant alors 37 doubles au lieu des 13 réservés. | Rejet avant l’appel natif. |
| P3-R2 | BLOQUANT | Le masque Swiss du Soleil peut masquer le recours à une Lune calculée par Moshier. | Refus pour le Soleil seul et capacité indisponible sans fichier lunaire. |
| P3-R3 | IMPORTANT | Le nom extrapolé du fichier diffère de la tentative native en 1800 et pour les dates négatives. | Contrôler la cause et le nom de fichier à minuit le 1er janvier 1800 et en l’an −100. |
| P3-R4 | IMPORTANT | Un chemin prioritaire peut contenir un séparateur masqué par la résolution de son chemin canonique. | Refuser la chaîne brute avant toute ouverture dans un processus neuf. |

### Première correction

Sur `94032256`, le relecteur clôt P3-R1, P3-R2 et P3-R4. Les quatre
systèmes autorisés sont contrôlés avant l’appel C. Le Soleil seul est
refusé sans source lunaire et le chemin prioritaire est contrôlé avant
sa résolution. V01, V06, le routeur et le bloc 16 Windows restent verts.

P3-R3 subsiste pour les dates négatives où le numéro de série coïncide
avec une série moderne. En −1900, `seplm24.se1` est hors couverture.
P3-R5, important, concerne la Lune seule à minuit le 1er janvier 1800.
Elle dispose des deux fichiers nécessaires, mais le contrôle supplémentaire
du Soleil apparent refuse le résultat. Vérifier les dépendances propres à
la mesure doit préserver le refus du repli partiel de P3-R2.

### Deuxième correction

Sur `021f45d4`, le relecteur clôt P3-R3 et P3-R5. Le nom de la série
conserve l’ère. La Lune réussit à la frontière de 1800 indépendamment
du refus du Soleil apparent. Les contrôles Windows et Linux réussissent.

P3-R6 est bloquant. La mesure lunaire dépend aussi du fichier planétaire
qui sert au calcul barycentrique. Il faut vérifier son chemin effectif
dans la session qui vient de calculer la Lune, y compris si un lien
symbolique redirige la lecture hors du répertoire autorisé.

### Troisième correction

Revue indépendante CLEAN sur `4ab7174744c09fd4f8f855c3328f5e73df8452f8`.
P3-R6 est clos. Le test Linux refuse le lien hors racine et préserve le
calcul de la Lune à la frontière de 1800. P3-R1 à P3-R5 restent clos.
V01 réussit, V06 compte 26 succès Windows et 27 Linux, le bloc 16
compte 437 succès Windows. Les contrôles CLI et HTTP concordent.
