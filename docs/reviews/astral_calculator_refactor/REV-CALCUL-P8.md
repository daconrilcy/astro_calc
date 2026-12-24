Avancée — Les lectures de B concordent sur les deux interfaces et dans les deux écoles.
Blocage — Aucun après les deux corrections relues.
Décision — Contrôler séparément les faits, la sélection et les capacités annoncées.

# Revue P8 · Faits et interfaces

Statut: closed

Aucun finding ouvert

Base `c6dcaf7`. Voir le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
et la [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P8.md).

## Vérifications du candidat

- T1. Pour chaque école, comparer l’ensemble des relations au témoin,
  aux lignes persistées et à la relecture. Vérifier le dictionnaire
  depuis le document seul et l’accès sans les libellés de projection.
- T2. Contrôler les deux familles de chemins, le droit d’accès aux
  faits, les schémas de réponse, les fenêtres et la liaison du thème.
  La reprise après changement de routeur ne modifie aucun fait.
- T3. Rejouer les deux écoles et les deux sorties CLI sur une base
  indépendante, puis comparer les diagnostics d’échec. La validation
  de capacité doit refuser le système polaire incompatible avant
  persistance, même si les positions géocentriques sont disponibles.

Les contrôles HTTP portent sur le routeur candidat. La migration des
consommateurs et la bascule coordonnée relèvent de P9.

## Revue initiale de l’arbre `d4b1c72`

Le relecteur relève trois défauts bloquants et un défaut important.

1. R1, bloquant. La validation des horoscopes accepte un identifiant
   illisible sans vérifier le thème, le client ni les instants.
   Elle rejette aussi à tort la fenêtre natale sans lieu. Exiger
   les mêmes préconditions que le calcul, sans persistance.
2. R2, bloquant. Une indisponibilité propre au rendu masque les faits
   exacts et les fenêtres. L’essai sur `p8_probe_r2` modifie un seul
   `label_template_en`. La publication 2 reste valide, mais la liaison
   de rendu ne l’est plus. Le rendu, les faits en relecture, une
   première demande moderne et une fenêtre de trois secondes échouent.
   La restauration du libellé rétablit la réponse initiale à l’identique.
3. R3, bloquant. La capacité pour les fenêtres et celle du routeur
   sont réservées séparément. Les sondes de découverte échappent
   au comptage. Vérifier la saturation croisée à une place, y compris
   après abandon HTTP, puis la libération et la reprise.
4. R4, important. Une latitude numérique de 91 degrés provoque une
   erreur de structure au lieu du diagnostic métier commun. Vérifier
   le 422 pour le nombre et le 400 pour la chaîne.

Les témoins de panne et les copies supplémentaires de cette correction
sont isolés dans le conteneur de P5, sous les préfixes `p8_probe_`
et `p8_c1_`. Une nouvelle exécution du test HTTP crée une nouvelle
clé technique. Sur la base déjà utilisée, les identifiants passent
alors de 1 et 2 à 3 et 4 tandis que les faits restent identiques.
Repartir de deux bases vides pour comparer les identifiants.
La comparaison avec `p8_probe_api` retrouve zéro écart sur les
deux passages CLI et les quatre sorties du validateur indépendant.

Sur cet arbre, V01 passe sous Windows avec les 57 tests de gouvernance,
V04 avec 15 tests Swiss et 12 sans Swiss, V09 avec 26 tests en
107,88 s et V11 avec 22 tests en 61,17 s. Le refus HTTP sans Swiss
passe dans une compilation distincte. Les 22 tests V11 de l’archive
Git du même arbre passent en 27,87 s sous Linux Bookworm x86-64.
Les quatre écarts de la revue exigent donc des témoins supplémentaires.

## Première correction

- R1. La validation appelle les mêmes opérations authentifiées
  que le calcul transitoire pour les deux périodes. Les témoins
  incluent un identifiant illisible, une autre école et une date
  hors couverture. Le lieu reste obligatoire pour le natal complet
  ponctuel. La fenêtre sans lieu est acceptée à la validation.
- R2. Deux vérifications distinctes conservent la liaison publiée.
  Le test HTTP altère la réponse de la fonction d’instantané dans un
  schéma privé et contrôle les deux décisions opposées. La recette
  CLI modifie un seul libellé de la table publique sur sa copie,
  puis simule séparément une indisponibilité SQL de cette table
  par renommage temporaire. Restaurer l’état initial entre les essais.
- R3. Le routeur et le service de fenêtres partagent le même budget.
  Le test à une place retient la tâche admise par un verrou SQL
  privé pendant l’abandon HTTP. Une fenêtre et les trois sondes
  reçoivent un refus. Le curseur reste intact, puis la fenêtre
  peut reprendre. Le verrou de test ne suspend pas Swiss en cours
  d’appel. Les tâches natives conservent leur autorisation jusqu’à
  leur sortie.
- R4. Pour les deux requêtes natales, le schéma vérifie le type
  et le moteur vérifie les bornes. La validation et le calcul
  refusent une latitude de 91 et une longitude de 181 en 422
  avec `INVALID_LOCATION`, et une chaîne en 400.

## Revue de la première correction

Sur `47b359996612bad276fd7d821eba239275defca6`, le relecteur clôt
R1, R3 et R4. Les deux essais de panne des libellés réussissent.
V08, V09 et V11 passent sous Linux avec respectivement 21, 26 et
27 tests. La comparaison complète V04 ne montre aucun écart entre
les deux écoles prises séparément, leurs relectures CLI et l’API.

R2 reste bloquant. La relecture de B avec le même client après
passage du seul `source_weight` solaire de 1 à 0,9 renvoie le
nouveau poids dans le dictionnaire. La publication du calcul reste
valide et le rendu est refusé. Un deuxième témoin rend la table des
profils de signal indisponible sur la copie. Le rendu échoue mais
les faits aussi, y compris pour un premier calcul et une fenêtre.
La restitution après restauration est identique à l’original.
Les copies de la deuxième correction portent le préfixe `p8_c2_`
dans la même recette PostgreSQL.

La validation Windows de cette première correction donne V01 et
57 tests de gouvernance, V08 21/21, V09 26/26, V11 27/27 et les
deux compilations de V04 avec 15 et 12 tests. Le test HTTP sans
Swiss réussit séparément. Les deux modes et les deux écoles sont
rejoués dans les processus CLI du validateur. Ses identifiants
dépendent des créations effectuées par V08. Sur deux bases vides
dédiées à V04, aucune normalisation des identifiants n’est nécessaire.

## Deuxième correction

La lecture des métadonnées des objets, des signes, des maisons,
des axes et des affinités de secte utilise la liaison des versions
de calcul et de projection. Le test HTTP substitue ensuite un poids
de 0,9 et une source en erreur dans un schéma privé. Pour chaque
cas, comparer les faits complets à la première lecture, vérifier
le refus du rendu et achever la fenêtre en trois requêtes. En CLI,
les essais sur les tables publiques de la seule copie de recette
complètent ces contrôles.

## Revue finale

Le relecteur indépendant rend CLEAN sur
`29e9b4f070f59517383a0e079e67b6e3db32f3bc`, après deux corrections.
R2 est clos. R1, R3 et R4 restent clos. Le poids solaire du
dictionnaire reste à 1 lorsque le profil en service passe à 0,9.
Le libellé de la modalité angulaire reste identique lorsque son
libellé en service change. L’indisponibilité SQL des signaux ou des
libellés ne bloque plus les faits. Chaque incident interdit le rendu
et la restauration le rétablit à l’identique.

Les contrôles Windows et Linux sont détaillés dans le suivi. Aucune
modification de code après la revue. Les deux rapports et les deux
suivis consignent le verdict et les dernières mesures.
