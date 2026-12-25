## Fenêtres natales · Optimisation

Avancée — Le moteur prépare deux segments de 32 secondes au maximum en parallèle et fusionne les observations dans l’ordre UTC.
Blocage — Aucun sur les 300 s. Les six journées simplifiées dépassent le maximum proposé de 120 s.
Décision — Conserver chaque seconde, la version de stockage et les faits complets des deux produits.

Le [plan](cadrage/plan-optimisation-fenetres-natales.md) est appliqué sur le moteur de base 7123a18. Le porteur a également autorisé la reprise immédiate dans calculation_interface et le volume Linux local avec synchronisation vérifiée. Les profils, le référentiel 009 et les éphémérides se-2026a sont inchangés.

**T1 à T3.** Dans la recette Docker Desktop, le même appel HTTP moderne de 120 secondes a pris 3,686 s avec le montage Windows et 0,957 s avec la copie Linux. Résultats identiques. La référence complète du 12 mars 1990 à Lyon a confirmé les 86 400 secondes en 96 blocs en 416,084 s hors pauses HTTP sur la copie Linux. L’interface de base a expiré après 46 800 secondes confirmées. Sous Windows, le banc séquentiel hors HTTP a pris 849,650 s. Ces observations isolées incluent de la concurrence avec des compilations. Elles ne constituent pas une distribution à froid et à chaud.

Sur 120 instants modernes sous Windows, la résolution des chemins prenait 607 ms sur 1 197 ms. Une session unique par instant au lieu de deux a donné 1 208 ms contre 1 209 ms sur un essai. La mémorisation des chemins a été écartée après reproduction d’une suppression pendant une session ouverte. Sur Linux, la résolution prend 4,3 ms sur 374 ms. Le moteur conserve la vérification à chaque appel natif, les sessions sur le même fil et le verrou global. La [procédure Docker](GUIDE_DEBUTANT_DOCKER.md#6-éphémérides-swiss-ephemeris) vérifie la copie Linux en lecture seule pour le calculateur. Un changement des fichiers hôtes doit être synchronisé.

Le client attend la réponse avant la reprise suivante. Le serveur refuse le chevauchement. Un 202 exige un jeton stable, un total stable et un curseur strictement croissant de 900 secondes au plus. Les pauses normales sont supprimées. Seule une reprise refusée pour saturation explicite peut attendre 0,5 puis 1, 2 et 4 s, dans le délai global de 300 s.

**T4 à T6.** Les positions lisent les champs typés demandés directement dans le JSON emprunté. L’index des orbes n’a pas justifié sa complexité. Les positions, la géométrie, les aspects et les mouvements restent dynamiques. Le simplifié ajoute signes, alternatives et avertissements aux mêmes faits complets. La restauration emprunte la valeur JSON et la lecture PostgreSQL transfère les valeurs au lieu de les cloner. Le digest, les versions et la transaction de confirmation restent inchangés. Le prototype de séries temporaires sans vecteur par clé a donné 1 098 ms contre 1 119 ms en médiane sur trois paires, écart comparable à la dispersion. Il est écarté.

**T7.** Sur 900 secondes, trois essais Linux par variante ont donné des médianes de 1 743, 912 et 730 ms pour un, deux et quatre fils. Sous Windows, deux fils ont donné 2 306 ms et quatre 2 416 ms. Le moteur Swiss utilise deux fils au maximum par calcul admis. Le verrou protège toujours les appels natifs. Un préfixe incomplet interrompt la fusion. Le bloc reste borné par 900 secondes et le quart du délai moteur. Les autres moteurs restent séquentiels par défaut.

**T8.** Sur une base isolée dont le nom respecte le garde p<chiffres>_suffixe, définir DATABASE_URL, ASTRAL_CALCULATION_TEST_DATABASE et ASTRAL_EPHEMERIS_PATH puis exécuter les contrôles suivants.

```powershell
cargo test --locked --release -p astral_calculator_http --test calculation_windows_tests --test calculation_windows_long_tests
cargo test --locked --release -p astral_calculator_http --test calculation_windows_benchmark benchmark_first_120_seconds -- --ignored --nocapture
cargo test --locked --release -p astral_calculator_http --test calculation_windows_benchmark benchmark_exhaustive_day -- --ignored --nocapture
```

Le banc accepte WINDOW_BENCH_DATE, WINDOW_BENCH_PROFILE, WINDOW_BENCH_PRODUCT, WINDOW_BENCH_BLOCK et les chemins WINDOW_BENCH_OUTPUT ou WINDOW_BENCH_COMPARE. Les sorties de recette restent locales. Utiliser les mêmes données et la même plateforme pour la comparaison exacte. Dans l’interface, ASTRAL_WINDOWS=1 active les douze cas de tests/windows.spec.ts sur le port 13102. Voir les revues du [calcul](reviews/astral_calculator_refactor/REV-FENETRES.md) et des [frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-FENETRES.md).

### Bilan T8

Moteur 20cc1df6 (mêmes sources exécutables que l’image 6448b464), interface c5726f4, Chrome et Docker Desktop, calculateur limité à quatre CPU et 4 Gio, volume Linux vérifié. Chaque cellule indique un essai du clic au tableau visible, en secondes. Les colonnes suivent les dates du 12 mars 1990, du 29 mars 2026 et du 25 octobre 2026, fuseau Europe/Paris.

| Produit et profil | 24 h | 23 h | 25 h |
| --- | ---: | ---: | ---: |
| Complet moderne | 191,199 | 161,691 | 170,115 |
| Complet traditionnel | 146,987 | 139,042 | 148,172 |
| Simplifié moderne | 143,031 | 132,789 | 145,674 |
| Simplifié traditionnel | 139,536 | 133,411 | 145,072 |

Sur six cas distincts par produit, médiane et maximum de 154,931 et 191,199 s en complet, 141,284 et 145,674 s en simplifié. Zéro expiration sur douze. Le complet respecte les propositions de 180 s en médiane et 240 s au maximum. Le simplifié dépasse les propositions de 60 et 120 s. Les 1 140 réponses 202 ont été suivies sans temporisation programmée. Aucun refus ni recul de saturation observé. Les douze réponses finales couvrent chacune 82 800, 86 400 ou 90 000 secondes selon la date. Pour reproduire la comparaison, produire les six références exhaustives sur 7123a18 avec le banc du candidat, puis comparer en profondeur result.facts et, en simplifié, result.simplified au JSON de référence de la date et du profil. Aucune différence observée. Les onglets n’ont déclenché aucun recalcul.

Un essai navigateur moderne par produit et par précision, sans expiration, a donné en complet puis simplifié 1,381 et 0,854 s en exact, 1,369 et 1,375 s à ±1 min, 3,421 et 2,915 s à ±15 min, 11,112 et 11,136 s à ±1 h. L’exact complet dépasse la cible de 1 s et reste sous les 3 s proposés. Cinq appels exacts concurrents d’une fenêtre longue ont abouti côté moteur en 0,839 s de médiane et 0,901 s au maximum. La campagne ne mesure pas séparément toutes les allocations ni l’attente du verrou face à la base. Les séries alternées de trois démarrages à froid et cinq essais à chaud par cas et version restent à réaliser pour qualifier la dispersion.

Les 36 tests de fenêtres, dont 50 h sans lieu, les 84 tests ciblés du calculateur, 3 d’exactitude, 25 de faits, 12 de prévisions et 20 de jobs ont réussi. Côté interface, les 23 tests Vitest, les parcours clavier, les dix variantes de calcul et les témoins d’arrêt et d’expiration forcée ont réussi. Format contrôlé sur les fichiers Rust modifiés, aucun nouvel avertissement Clippy sur les cibles comparées. Revues indépendantes CLEAN après une correction sur chaque dépôt.

## Calcul astrologique · P10 · Exactitude et retour de génération

Avancée — Les dix lots sont validés sur le périmètre du plan.
Blocage — Aucun après la relecture indépendante de la correction 1 de P10.
Décision — Clore la recette et maintenir G4 avant toute diffusion.

Les revues du [calcul](reviews/astral_calculator_refactor/REV-CALCUL-P10.md)
et des [frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P10.md)
portent sur les critères du [plan](cadrage/plan-corrections-calcul-astrologique.md).

### T1 · Références et périmètre de mesure

V00 sur `main@34c31fa` donne un arbre propre et aucune instance de
développement Astral. Le contrôle initial de la copie PostgreSQL 18.7
donne la révision 009, 16 services, deux écoles avec 12 domiciles
chacune, zéro thème et zéro job. Les bases `p10_*` sont des copies
isolées de recette. Les sorties Windows sont sous `tmp_target/p10-*`,
les extractions Git et journaux Linux sous `tmp_target/p3-p6-p10*`.
La compilation et la validation de SOFA utilisent deux conteneurs
éphémères sans réseau sous le label `astral.recette=calcul-p10`.

#### Comment refaire les références

Les [vecteurs](../tests/fixtures/calculation/accuracy_vectors.json)
servent hors ligne. Les cas A à H sont ceux de la matrice historique.
Les quatre contrôles complémentaires sont à midi UTC le 1er janvier
1980, le 29 février 1992, le 1er janvier 2017 et le 21 juin 2026.
Le lieu de Paris est repris pour tester également les angles de ces
quatre dates. Les coordonnées géocentriques n’en dépendent pas.

- L’[API Horizons](https://ssd-api.jpl.nasa.gov/doc/horizons.html)
  a reçu dix demandes le 24 décembre 2026 UTC, une par cible avec
  les douze jours juliens de test. Aucune localisation ni donnée de
  client n'a été envoyée. La fixture conserve paramètres, identifiants
  des cibles, éphémérides, version de l'API et date de chaque extraction.
  Les dates renvoyées dans le CSV trié sont contrôlées avant association
  à chaque cas. La [grandeur 31](https://ssd.jpl.nasa.gov/horizons/manual.html)
  donne la longitude et la latitude écliptiques apparentes de date,
  géocentriques, selon IAU 1976/1980. Les onze dates après 1972 sont en
  UTC. Pour G, le temps UT de la demande est le jour UT1 de la conversion
  historique, avant l’introduction du temps UTC utilisé par Horizons.
- La distribution [SOFA C du 11 octobre 2023](https://www.iausofa.org/2023-10-11c)
  est compilée en bibliothèque locale sous Bookworm. Son programme
  officiel `t_sofa_c` rend `validation successful`. Le temps sidéral
  apparent de Greenwich est `iauGst06a(UT1,TT)`. L’obliquité vraie
  additionne `iauObl06(TT)` et la nutation en obliquité de
  `iauNut06a(TT)`, soit le modèle IAU 2006/2000A. Les couples de jours
  sont décomposés à partir de J2000, à l'équinoxe de date pour les
  positions. Les entrées UT1 et TT viennent de `utc_to_jd` de Swiss
  Ephemeris 2.10.03 en calendrier grégorien. Leur concordance avec le
  service est contrôlée séparément.
- Pour refaire les [maisons](https://www.astro.com/swisseph/swisseph.htm),
  ajouter la longitude est au temps sidéral pour obtenir θ. Avec ε
  l’obliquité et φ la latitude, le méridien vaut
  `atan2(sin θ, cos θ cos ε)` et l'intersection orientale
  `atan2(cos θ, −sin θ cos ε − tan φ sin ε)`. Les deux autres angles
  sont opposés. Pour Placidus, convertir une longitude λ en ascension
  droite α et déclinaison δ. Calculer le semi-arc diurne
  `D = acos(−tan φ tan δ)`. Résoudre par dichotomie sur le quadrant
  l'équation `α − θ = k D / 3` pour XI et XII, puis
  `α − θ = D + k (180° − D) / 3` pour II et III, avec k égal à 1 ou 2.
  Compléter par opposition. Porphyre divise les quadrants écliptiques
  en trois. Les deux autres domifications avancent par pas de 30°
  à partir de l’ascendant ou du début de son signe. L'attendu ne fait
  appel à aucune fonction de maisons du moteur.
- Le contrôle d'intégration de la vitesse emploie `calc_ut` avec
  fichiers Swiss et vitesse. La hauteur est la composante géométrique
  de `azalt` sur les coordonnées équatoriales topocentriques, au niveau
  de la mer. Les drapeaux effectifs sont vérifiés pour chaque appel.
  Ces deux mesures partagent le moteur et ses fichiers avec le produit.
  Le contrôle JPL est indépendant pour les deux coordonnées planétaires.
  Les écarts absolus sont convertis en secondes d'arc, après réduction
  circulaire pour les longitudes, les angles et les cuspides. La vitesse
  se mesure en secondes d'arc par jour.

#### Résultats de V15

Le test `calculation_accuracy_tests` en mode release sur l'arbre Git
`20aaf4c1` prend 191,71 s sous Windows et 158,18 s sous Linux amd64
dans le conteneur Rust 1.95 Bookworm pour cette seconde plateforme.
Pour refaire la comparaison, utiliser les commandes V15 du plan et
deux bases 009 vierges de calculs. Définir `ASTRAL_ACCURACY_OUTPUT`
sur un répertoire vide distinct par cible, monté en écriture dans le
conteneur. Ajouter `--nocapture` après les options du banc pour lire
les maxima par cas, école, système et famille. Les trois tests couvrent
la matrice et deux permutations négatives Neptune/Uranus. L'identité
est vérifiée par une table témoin code, numéro Swiss et cible Horizons.
Le choix du vecteur dépend du code de l'objet. Les 120 coordonnées
et leurs dates ont été relues indépendamment sur les réponses JPL.

Maxima sur les deux plateformes et les deux écoles, en secondes d'arc
et en secondes d'arc par jour pour la vitesse. Les zéros numériques
sont arrondis à neuf décimales. La dernière colonne compte les écarts
de catégorie sans tolérance. Les deux jours juliens concordent à cette
précision en secondes de temps. La limite appliquée vaut 1″ par mesure
angulaire et 1″/jour par vitesse.

| Cas | Longitude | Latitude | Angle | Cuspide | Hauteur | Vitesse | Catégories en erreur |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 0,065075223 | 0,059053743 | 0,000717337 | 0,000770639 | 0,000000000 | 0,000000149 | 0 |
| B | 0,096464631 | 0,096319861 | 0,000293819 | 0,000742386 | 0,000000000 | 0,000000000 | 0 |
| C | 0,085500235 | 0,106060795 | 0,000221518 | 0,000289480 | 0,000000000 | 0,000000079 | 0 |
| D | 0,049573862 | 0,099422413 | 0,000163149 | 0,000198286 | 0,000000000 | 0,000000000 | 0 |
| E | 0,084652536 | 0,039140140 | 0,000122888 | 0,000162682 | 0,000000000 | 0,000000000 | 0 |
| F | 0,084922301 | 0,047672735 | 0,001070074 | 0,002123768 | 0,000000000 | 0,000000000 | 0 |
| G | 0,250145975 | 0,065152174 | 0,000954159 | 0,001089194 | 0,000000000 | 0,000000138 | 0 |
| H | 0,067631512 | 0,077518684 | 0,000193826 | 0,000307406 | 0,000000000 | 0,000000000 | 0 |
| I | 0,079247568 | 0,084181702 | 0,001141658 | 0,001141658 | 0,000000000 | 0,000000000 | 0 |
| J | 0,085237629 | 0,049131984 | 0,001111123 | 0,001370959 | 0,000000000 | 0,000025889 | 0 |
| K | 0,071331981 | 0,037849085 | 0,000531429 | 0,000592943 | 0,000000000 | 0,000000000 | 0 |
| L | 0,090633105 | 0,044107452 | 0,000138425 | 0,000242750 | 0,000000000 | 0,000000000 | 0 |

Pour chaque école et chaque plateforme, A–H donnent 32/32 calculs
experts et 32/32 relectures HTTP 200 identiques, 320 positions
planétaires, 128 angles, 384 cuspides et maîtrises, 96 maîtrises
historiques et 64 placements MC/FC vérifiés. I–L ajoutent quatre
calculs et quatre reprises en Placidus, pour un total de 120 couples
corps/instant distincts. C et E totalisent 64 appels par école pour
quatre systèmes et quatre niveaux, dont 16 déjà comptés en expert.
Les faits restent identiques. Les schémas
du résultat, des faits et de la projection passent. B est le témoin
sans conjonction dans la projection. Les liens de preuves et les aspects
retenus sont contrôlés, y compris les paires absentes à tort.

Sur les 213 paires historiques hors filtre, chaque école retrouve
45 applications, 48 séparations, quatre exactitudes entre corps,
deux exactitudes aux angles et 114 états indéterminés. L'ancienne
orbe d'un angle de B diffère au plus de 10,346624″ de la valeur
recalculée. Le témoin historique arrondi précédait la correction
UT1 de P3. Il sert à contrôler les phases. L'angle lui-même est
comparé à SOFA à UT1 et TT alignés, avec le même seuil que les autres.

Pour chacune des 778 occurrences planétaires orientables des premiers
appels experts, soit 268 clés distinctes cas/école/paire/aspect, relever
les longitudes à UT1 ± 60/86 400 jours par `calc_ut`, drapeaux
`SWIEPH | SPEED` vérifiés. Les 240 coordonnées voisines sont dans la
fixture. Calculer à chaque pas la valeur absolue de la différence entre
la distance circulaire des deux corps et l'angle de l'aspect. La
variation doit être strictement négative sur les 364 applications et
positive sur les 414 séparations. Le plus petit écart en valeur
absolue à ±60 s est 0,0000067332°. Le contrôle complémentaire à
±30 s puis ±1 s, réalisé pour toutes les paires, confirme les mêmes
signes sans ambiguïté. Les exactitudes et angles sans vitesse sont
contrôlés séparément. V07 conserve les témoins aux frontières.

La comparaison récursive par fichier puis par clé et indice, sans
exclusion, compte 6 700 écarts numériques sur 240 paires de JSON.
Aucune différence de structure, catégorie, texte ou identifiant.
La vitesse varie au plus de 0,000025889″/jour, les autres grandeurs
angulaires de moins de 0,000000001″ et les scores de moins de
6 × 10⁻¹³. Ces écarts de calcul flottant ne changent aucune décision.

Dans les 128 réponses C et E de chaque plateforme, les faits gardent
toujours la conjonction Soleil–Lune ou Soleil–Saturne. La sélection
éditoriale l'affiche 64 fois pour C et 24 fois pour E. Pour E elle
l'écarte en compact et standard, ainsi qu'en maisons égales aux
autres niveaux. Sur les 88 occurrences rendues, les trois champs
valent respectivement `Intensification`, `Aucune tonalité` et
`Amplifying`. La comparaison porte aussi sur les reprises.

### T2 · Installation, réseau et retour contrôlé

#### Instances mises en service en recette

Les deux séries partent d'une base de recette SQL 009 sans thème,
puis utilisent chacune une copie peuplée montée de 004 à 009. Les
opérations SQL emploient le conteneur PostgreSQL 18 de P5, le port
local 56205 et des bases distinctes pour chaque suite et chaque
plateforme. V02 vérifie en plus les installations depuis zéro,
l'annulation transactionnelle après erreur et la répétition de
migration. Les profils et le catalogue sont relus en service.

- Windows utilise les exécutables issus de `cargo build --locked`
  des quatre paquets du Compose et du CLI avec Swiss. Douze démarrages
  négatifs sur les copies sans jeton, sans garde, avec catalogue
  incorrect ou mauvaise révision échouent aux contrôles de préparation.
- Les quatre Dockerfiles Bookworm du candidat sont construits depuis
  `git archive 71cd7133`. La construction alternée de deux générations
  partageant le cache de compilation a d'abord échoué sur un module
  `civil` absent dans l'ancienne version. Relancer la construction
  avec `--no-cache` et un `BUILDKIT_CACHE_MOUNT_NS` propre à la
  génération. Les quatre images ainsi reconstruites ont démarré.
  Le passage de `71cd7133` à `20aaf4c1` ne change que le banc V15,
  sa fixture et le présent compte rendu. Aucune source d'exécution,
  dépendance, configuration ou donnée servie n'a changé.
  Les temps sont de 68,60 s pour le calculateur, 63,69 s pour
  l'API, 66,86 s pour le worker et 32,87 s pour la passerelle.
  Vérifier la révision de chaque image et les échanges après démarrage.
- Les ports du calculateur, de l'API et de la passerelle sur
  127.0.0.1 sont 56320–56322 puis 56330–56332. La configuration
  Linux est lue par `docker compose config` sur la copie Git et
  adaptée aux réseaux de recette P5 et P9, aux ports, aux noms de
  conteneurs et aux copies Swiss. Les images et conteneurs de recette
  portent `astral.recette=calcul-p10`. Le fournisseur unique est
  `fake`, le bloc dure une seconde et les migrations automatiques
  sont désactivées. Les quatre services de chaque génération sont
  arrêtés après drainage. Aucune admission sur une cible partagée.

Sur chaque plateforme, huit comparaisons complètes de B entre CLI
et HTTP sont identiques, pour deux écoles, deux modes et deux appels.
Les deux écoles annoncent la référence 2, chacune avec douze maîtres
principaux. Les neuf services actifs ou bêta correspondent au catalogue
sur les cinq références de contrat, les six schémas horoscope sont
accessibles et les neuf services désactivent la notification publique.

Les scripts de calcul simplifié rendent cinq refus attendus et deux
succès nominaux. La fenêtre de trois secondes passe par deux reprises.
Les deux décalages de New York rendent deux instants séparés de 3 600 s.
La fenêtre double atteint six secondes après cinq réponses de progrès,
sans lecture ponctuelle. Les quatre lectures natales de la passerelle
et les trois niveaux hebdomadaires passent, y compris la journée sans
preuve pour le niveau de base. Le cas sans éléments suffisants échoue
en 502 sans exposer de faits. Le quotidien, les six scripts horoscope
avec fournisseur factice, le job simplifié idempotent et le parcours
natal aboutissent. Chaque copie de première installation contient
17 thèmes, 14 jobs terminés, 98 traces liées à 13 exécutions, zéro
trace orpheline et aucun job en attente ou en cours.

#### Répéter D6 sur une copie de chaque plateforme

1. Repartir du lecteur `6421479` reconstruit avec son propre schéma
   004 et de 32 thèmes historiques, ID 1 à 32. Dupliquer la base à
   l'arrêt. Garder une copie pour le retour. Sur l'autre, exécuter
   deux fois l'importateur avec la cible isolée explicite,
   `--expected-revision 009 --admission-closed`, puis `--verify-only`.
   Aucun réimport de la copie. Comparer les lignes sur toutes les
   colonnes historiques, par ID croissant. Les 32 calculs, 852 aspects,
   448 positions, 384 cuspides, 32 charges d'interprétation et
   1 430 signaux restent égaux. Les deux autres tables de résultats
   initialement vides le restent à la migration.
2. Sur 009, soumettre en moderne les cinq naissances du 11 au 15 mars
   2002 à 11 h 30 UTC à Paris puis les deux parcours de jobs natal
   et simplifié. Vérifier sept thèmes terminés de version
   `calculated_chart_v2` et deux jobs terminés. Fermer l'admission,
   vérifier le drainage et déconnecter les quatre services. Isoler
   cette génération avec ses écritures. Sur les deux bases, il reste
   zéro autre connexion, aucun job en cours ou en attente.
3. Avec la même cible explicite et admission fermée, lire la borne
   par `--read-chart-id-high-water` sur les deux bases. Les bornes
   sont 39 et 32. Réappliquer deux fois `--reserve-chart-ids 39`
   sur la copie 004 et relire 39. La marge de l'entier permet la
   réouverture isolée du seul calculateur antérieur. Les demandes
   de jobs de la génération retirée ne lui sont jamais routées.
4. Appeler avec les ID 33 et 39 les deux chemins de l'ancien lecteur
   pour le quotidien et la période. Les huit accès rendent 422
   `HOROSCOPE_NATAL_CHART_NOT_FOUND`. Les ID 1 et 32 rendent 200.
   Créer les huit thèmes du 11 au 18 avril 2003 à partir de l'exemple
   parisien v1. Les ID attribués sont exactement 40 à 47. Les huit
   refus se répètent et les ID 1, 32, 40 et 47 fonctionnent sur
   chaque chemin. Arrêter le lecteur. Les insertions et changements
   d'ID explicites vers 33 et 39 échouent par la garde SQL.
   La nouvelle borne à reporter à la transition suivante vaut 47.
5. Les anciennes lignes restent identiques dans les deux copies et
   les sept calculs et deux jobs de la génération retirée restent
   présents dans la seule copie 009. La répétition sous Linux donne
   les mêmes résultats que sous Windows. Conserver cette séparation
   en cas de retour effectif. La recette ne vaut pas accord de cible
   pour G4.

#### Contrôles de la correction 1

La révision source `20aaf4c1` est contrôlée par les commandes de la
section 7 du plan. Les nombres de tests incluent les recouvrements
entre commandes. Les durées de campagne sont arrondies à la seconde
et comprennent les compilations et attentes de verrou Cargo. Les
deux séries utilisent des bases distinctes par commande.

| Commande | Tests Windows / Linux | Secondes Windows / Linux |
|---|---:|---:|
| V01, compilation et gouvernance | 58 / 58 | 12 / 126 |
| V02, installation et migration atomique | 1 / 1 | 176 / 147 |
| V03, catalogue et API | 18 / 18 | 98 / 102 |
| V04, tests CLI hors les appels comparés ci-dessus | 11 / 11 | 3 / 8 |
| V05, profils | 12 / 12 | 5 / 9 |
| V06, éphémérides | 15 / 16 | 15 / 19 |
| V07, géométrie | 72 / 72 | 7 / 10 |
| V08, persistance | 18 / 18 | 43 / 44 |
| V09, fenêtres courtes | 26 / 26 | 81 / 76 |
| V10, horoscopes et HTTP | 35 / 35 | 134 / 132 |
| V11, faits, autorisations, schémas | 27 / 27 | 95 / 94 |
| V12, passerelle | 24 / 24 | 42 / 46 |
| V13a, V13b, V13c | 16 + 46 + 67 / 16 + 46 + 67 | 2 + 38 + 40 / 10 + 49 + 49 |
| V15, tests release hors compilation | 3 / 3 | 192 / 158 |

Tous ces contrôles rendent 0. Le contrôle Linux supplémentaire de
V06 vérifie le refus d'un lien de fichier planétaire sortant du
répertoire. L'utilitaire ignoré de V13c, `export_llm_schemas`, écrit
les schémas à la demande. Les comparaisons des contrats publiés ont
bien tourné. Le contrôle indépendant Windows reprend les 58 tests
de gouvernance et les trois de V15 en 152,47 s pour cette dernière
suite. Les 240 fichiers sont identiques octet par octet aux 240
de la passe Windows avec journal.

V14 retrouve les 57 chemins de P9, dont 7 dans le calculateur, 3
dans son service HTTP, 3 dans la passerelle, 6 dans le LLM, 6 dans
les contrats, un dans les données, 31 dans les tests et zéro dans les
scripts. Le seul changement de P10 dans les crates est l'inscription
du banc de tests. Les 86 assertions de l'interface de recette, les
18 routes de la passerelle et le catalogue des services conservent
le comportement validé en P9. Aucun appel de fournisseur réel.
L'activation attend toujours un accord sur la cible et la confirmation
des clients extérieurs au dépôt.

V16 reprend la commande intégrale du plan avec le profil de test
optimisé (`CARGO_PROFILE_TEST_OPT_LEVEL=3`, `CARGO_PROFILE_TEST_DEBUG=0`,
`CARGO_INCREMENTAL=0`). Sur les 517 tests Windows et 518 Linux,
aucun échec, aucun ignoré, aucun filtré. Durées totales observées
de 2 532 s et 1 001 s. Les six tests longs prennent respectivement
1 902,14 s et 343,48 s. Ils parcourent 180 000 secondes pour chaque
fenêtre mondiale, dont 200 blocs de 900 secondes en HTTP. Les deux
autres parcours exhaustifs couvrent le signe lunaire stable de janvier
2000 avec longitude variable et les changements de signe de mars 2024.
La qualification G2 vaut pour le corpus aligné et les sources citées.

## Calcul astrologique · P9 · Transmission des faits et droits des demandeurs

Avancée — Les dix-huit routes et neuf services actifs ou bêta utilisent les contrats versionnés.
Blocage — Aucun sur P9 après quatre corrections et leur relecture indépendante.
Décision — Qualifier les deux plateformes en P10 avant toute activation.

V00 sur `main@30cd8c5` donne un arbre propre et les seules compositions
de recette du plan. Aucune instance Astral de développement en service.
Les copies de recette `p9_t1`, `p9_contracts`, `p9_gateway` et
`p9_gateway_tests` reprennent la révision 006 de `p6_c0r_a` sur
PostgreSQL 18.7 dans le conteneur de P5. Avant raccordement, les
deux profils publiés avec leurs références, les 16 services d’intégration
et les six services d’horoscope sont présents. Les copies ne contiennent
aucun thème. Les fichiers de recette de la vague sont sous `tmp_target/p9-*`.

### T1 · Soumettre un natal à la passerelle

Les douze chemins publics `/v2/natal/` combinent deux formats, trois
niveaux et deux modes, avec ou sans inspection. Le corps v3 précise
l’école, la révision du référentiel, les systèmes et la précision de
la naissance. Le niveau de lecture vient du chemin. La passerelle
transmet `Idempotency-Key` et `X-Window-Resume-Secret` au calculateur.
Le calculateur distingue les thèmes des utilisateurs de cette passerelle
par leur client technique et l’empreinte du secret. Pour une fenêtre,
le demandeur poursuit sur le même chemin avec les mêmes données et
`X-Window-Resume: true`. Une progression 202 indique le chemin public.
La réponse terminale conserve le résultat structuré. Les deux formats
de fenêtre donnent `reading_status=unavailable` sans génération.

Le calculateur de recette écoute sur un port éphémère de la boucle
locale. La bibliothèque de test `tests/calculation_support/` vérifie
la base et son schéma avant de le lancer. La passerelle utilise le même
client HTTP qu’en service. Le générateur factice compte les préparations
d’explications et les lectures. En inspection le demandeur voit la
requête de lecture, sans préparation ni génération. Pour un instant
précis, les maisons dominantes sont celles de `chart_emphasis.dominant_houses`.
Le test relit ce champ du calculateur réel, y compris les numéros des
maisons. Les explications indisponibles n’exposent aucun message brut
du fournisseur.

Le premier passage V11 a trouvé une réponse 400 à un secret trop
court. Le contrôle d’accès rétabli répond 401 et les 27 cas V11
passent. Après séparation du montage de recette et des contrats,
la vérification de toutes les cibles et les 57 tests de gouvernance
V01 passent sans modifier les gardes. Les trois tests de délai du
client LLM vérifient notamment qu’une période n’est pas régénérée
après un délai dépassé. La référence V13a avant T2 donne 13 succès.

V12 sur le raccordement natal donne 19 succès. Les dix tests natals
comprennent les 24 combinaisons chemin et école sur B. Les contrôles
de progression suivent les deux occurrences de l’heure de New York
le 3 novembre 2024. Une demande de trois secondes locales couvre six
secondes UTC, en trois blocs de deux. Une tentative avec le mauvais
secret, le mauvais produit ou l’autre école laisse le curseur inchangé.
Une relecture terminale redonne le même calcul. Le faux succès d’une
autre école et une progression accompagnée d’un résultat sont refusés.

### T2 · Horoscopes liés au thème

Les quatre copies `p9_t2`, `p9_t2_gateway`, `p9_t2_llm` et
`p9_t2_tests` reprennent la même base 006 sans thème. Le référentiel
contient les six services, trois corps de transit et trois tranches
de pondération éditoriale. Le service Premium local référence Placidus.
Le contrat candidat transporte le système demandé en plus des
coordonnées. Le secret fourni lors de la création du thème est requis
pour sa consultation par l’intermédiaire de la passerelle.

La passerelle appelle le calculateur et le serveur LLM sur deux ports
locaux éphémères. Les six versions quotidiennes et sur sept jours
acceptent les deux écoles. Le générateur factice reçoit la sélection
ordonnée, le demandeur reçoit aussi le calcul complet. Trois corps en
transit et quatorze cibles natales restent identifiables. Au septième
jour le carré de Mars à Uranus natal a un orbe de 0,312512° à 10 h UTC.
Déplacer l’observateur de Paris à Sydney conserve le ciel géocentrique
et change les maisons dans les douze créneaux Premium.

Le premier passage a révélé deux refus de calculs valides. Le contrôle
local attendait encore l’ancien format des quatre angles et des douze
cuspides. Sur une période dense, les huit premiers éléments pouvaient
tous appartenir au même jour. Le tri privilégie maintenant la couverture
des dates puis l’orbe et une clé stable. Les faits restent complets.
Un thème d’une autre école ou d’un autre demandeur rend 409 avant
génération. La permutation des tableaux conserve les références et la
sélection. Les doublons sont refusés.

Sur Windows, V12 donne 20 succès, V13a 14, les constructeurs de
l’application 7 et V11 27. V01 compile toutes les cibles et les 57
tests de gouvernance passent. Sur 46 fichiers Rust modifiés ou créés
à cette étape le maximum est de 593 lignes. La complexité des fonctions
modifiées culmine à 15. La fonction de persistance d’horoscope mesurée
à 39 est inchangée.

### T3 · Isoler les travaux d’intégration

Les deux suites de départ donnent 22 succès sur 006. Les copies
`p9_t3_a`, `p9_t3_emptyjobs`, `p9_t3_jobs`, `p9_t3_sql` et
`p9_t3_tests` n’ont ni table de jobs ni table de générations au départ.
La copie `p9_t3_hist` contient ces tables et les 32 thèmes de la recette
historique. Elle a reçu un travail terminé de chaque service, soit seize
résultats synthétiques antérieurs. Seul le natal simplifié annonçait
les notifications. Les six horoscopes appellent le calculateur malgré
leur mode de calcul déclaré à `none`.

Les bases `p9_007_a` et `p9_007_b` sont créées vides.
`p9_007_upgrade` reçoit la copie de 006 sans les tables du LLM.
`p9_007_hist` reprend la copie historique avec les seize jobs.
L’exécuteur de migration applique les prérequis des générations et
les index d’unicité avant d’enregistrer 007. Les anciennes lignes
gardent leurs deux nouvelles colonnes nulles. Pour chaque nouveau
calcul, la combinaison du locataire, de la clé technique, de
l’empreinte du secret et de la clé d’idempotence est unique.

Sur les quatre bases, installation ou mise à niveau, rejeu, puis
`--verify-only` réussissent. Les trois bases sans historique ont
169 tables, 1 884 lignes et 231 clés étrangères. L’inventaire compare
les colonnes, contraintes et index de la première installation à ceux
de la mise à niveau. Les 2 666 éléments correspondent. Les 49 tables
de l’historique contrôlé sont inchangées. Les 24 colonnes d’origine
des seize jobs gardent leur contenu. Les onze identifiants de calcul
réservés correspondent aux onze services protégés. La table de
réservation conserve les seuls UUID après purge afin que la route
d’audit ne rende aucun contenu lié au job.

Les onze exemples d’intégration passent chacun la validation JSON
Schema 2020-12 du contrat de soumission et de leur contenu. Les cinq
services de lecture sur contenu fourni conservent leurs données v1.
Les deux services planifiés restent fermés.

La recette de notification utilise le projet Compose
`astral-calcul-p9-hub`, le conteneur `astral-calcul-p9-hub-mercure-1`,
son réseau `astral-calcul-p9-hub_default` et le port local 56209.
La configuration est dans `tests/fixtures/calculation/mercure.compose.yaml`.
L’image préexistante `dunglas/mercure:v0.16` est conservée. Les
répertoires de données et de configuration sont en mémoire.
L’éditeur et l’abonné emploient des clés de recette distinctes.

La suite V02 a d’abord tenté de recréer l’ancienne unicité sur deux
travaux qui partageaient déjà la même clé. Elle contrôle maintenant
le refus de cet index sur l’état initial, puis vérifie la coexistence
des deux demandeurs. Elle passe en 125,40 s. Le montage d’audit ajoute
les extensions SQL nécessaires à la lecture des générations ordinaires.
Sur un ID sans lien avec les jobs cette lecture donne 200. Sur un ID
réservé elle donne 404 avant le rattachement et après la purge.

V13b donne 32 succès, dont sept avec PostgreSQL et le routeur réel.
Le catalogue public en montre neuf, onze avec les deux services
planifiés. Les soumissions concurrentes de deux clients d’un même
locataire donnent deux identifiants. Le rejeu par le premier retrouve
son travail. Le changement d’école sur la même clé rend 409. Un
résultat historique ne peut être repris comme travail courant.
L’abonné anonyme reçoit les témoins, dont un message inoffensif
du véritable éditeur. Les deux issues de test, succès et erreur,
sont consultables par leur propriétaire. Le garde refuse les envois
même si le descripteur annonce à tort les notifications. Le test
de T3 écrit les issues en base et exerce directement le garde.
L’exécution concurrente des workers fait l’objet de T4.

### T4 · Protéger la reprise et la fin du traitement

Avant la migration, les quatre colonnes de possession et de progression
sont absentes de la copie 007. Les essais utilisent `p9_t4_sql`,
`p9_t4_tests`, `p9_t4_worker`, `p9_t4_app` et `p9_t4_both`. Les
deux bases vides `p9_008_a` et `p9_008_b`, la mise à niveau
`p9_008_upgrade` et la copie historique `p9_008_hist` isolent les
vérifications d’installation des écritures de simulation.

La première tentative a confondu les contraintes de non-nullité
de PostgreSQL 18 et celles de vérification de la possession.
La transaction annulée a laissé la copie 007 sans colonne nouvelle.
Le contrôle examine désormais séparément les types et la non-nullité
des colonnes, puis les trois contraintes de vérification.
L’installation, la montée, le rejeu et le contrôle de version passent
sur les quatre bases. Les deux inventaires de schéma comparés donnent
2 674 éléments identiques. Les 26 colonnes antérieures des seize jobs
sont conservées, avec les onze réservations des identifiants protégés.
Les 32 thèmes conservent leurs 448 positions, 384 cuspides et
852 aspects de la génération historique.

V02 passe en 130,72 s avec la montée depuis 007, le rejeu, les refus
de dérive et le retour transactionnel. Le contrôle complémentaire sur
`p9_t4_diag` refuse l'absence de `lease_run_id`. Chaque prise réserve
un identifiant de génération avant le premier appel. Les mutations
comparent le jeton et l'échéance après la prise du verrou PostgreSQL.
Le test bloque l'écriture derrière une transaction jusqu'à expiration.
La progression, le renouvellement, le succès, l'échec et le rejet de
sécurité sont alors tous refusés. Une prise vivante renouvelle son
échéance de trois secondes sans changer de jeton. Une erreur transitoire
conserve la progression et le total déjà confirmés.

Au premier essai, le client comptait cinq champs au lieu de six sur
le 202 et refusait le résultat final quand le décalage UTC facultatif
était nul au lieu d'être omis. Les deux fenêtres de six secondes
passent désormais par le calculateur réel, avec une seconde par bloc.
Le premier worker est suspendu après l'écriture côté calculateur.
Son remplaçant récupère le bloc, avance jusqu'à six et confirme
le résultat. La réponse tardive ne change plus le travail. La lecture
reste indisponible sur les deux fenêtres, complète et simplifiée.
Le fournisseur compte zéro appel et aucun bloc ne consomme de tentative
d'erreur. Le test utilise un abonnement ouvert avant la soumission.

Pour rejouer V13c, démarrer le fichier Compose de T3 avec `-p
astral-calcul-p9-hub`, choisir une copie 008 sans travail en attente
et renseigner `ASTRAL_LLM_CONTRACTS_DIR` sur `contracts/llm`.
Utiliser l'URL locale `http://127.0.0.1:56209/.well-known/mercure`
dans `ASTRAL_LLM_MERCURE_URL`. Émettre pour la seule recette un JWT
HS256 court avec la clé d'édition du fichier Compose et le droit
`mercure.publish = ["*"]` dans `ASTRAL_LLM_MERCURE_PUBLISHER_JWT`.
Les doubles configurent leurs modèles en mémoire. Aucun modèle distant
n'est sollicité.

La première lecture exacte a révélé que la traduction changeait
`signal:aspect:sun:ic:opposition` en identifiant contenant un libellé
français. Le normaliseur préserve maintenant `id` et `fact_id` dans les
preuves. Le double recopie directement une référence à l'angle. Les
14 tests de preuve et d'injection passent avec les libellés traduits.
Le même thème donne une lecture d'horoscope pour le demandeur initial.
Un autre secret déclenchait une nouvelle tentative. Les orchestrateurs
propagent maintenant le refus terminal du calculateur, sans ses détails.

V13c sur `p9_t4_race_g` donne 58 succès, dont 14 contrôles de jobs
en 40,25 s. Seul l'outil d'export des schémas reste ignoré. Les deux
naissances exactes se terminent chacune à la deuxième prise. La base
contient deux générations natales réussies. Les deux fenêtres aboutissent
chacune à la sixième prise avec zéro erreur. Les jobs d'horoscope liés
donnent un succès et un refus définitif `INVALID_INPUT`. Les treize tests
complémentaires du client et de l'exécuteur passent, ainsi que V01 et
les 57 contrôles de gouvernance.

Après découpage du scénario de course, la copie `p9_t4_race_h`
redonne les 58 succès dont les 14 tests de jobs en 38,87 s.
La complexité mesurée de `race` reste de 16. Cette fonction de test
maintient l'ordre des deux prises, du déblocage, des vérifications
et de la fermeture des serveurs sans condition ni boucle dans le corps.

### T5 · Installation, catalogue et migrations des clients

V14 relève 91 chemins avant retrait. Les chaînes de sous-contrat des
projections, les refus d'entrées retirées et les calculs historiques de
comparaison nécessitent un classement distinct des émissions actives.
Les noms construits par les appelants et les contrats servis en base
complètent cette recherche. La [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P9.md)
répertorie les groupes concernés.

Sur 008, la copie sans thème ne contient ni table de réservation des
numéros de thèmes ni `llm_model_characteristics`. La copie historique
contient déjà les caractéristiques de modèles et 32 thèmes. La colonne
d'identité des thèmes est un entier `GENERATED BY DEFAULT`. Une valeur
explicite peut donc contourner le simple redémarrage de la séquence.

Les premières installations 009 sur `p9_009_a` et `p9_009_b`, la montée
depuis 008 sur `p9_009_upgrade` et `p9_009_hist` et leur rejeu réussissent.
Les trois états sans historique ont 203 tables, 2 244 lignes et 240 clés
étrangères. Les 3 241 éléments de schéma comparés correspondent.
Les seules différences entre les données des trois installations sont
des dates techniques de création ou de mise à jour. La comparaison
sur 44 tables historiques ne relève aucun changement. Les trente colonnes
des seize jobs, les onze réservations d'audit et les 32 thèmes sont
conservés. Les copies de travail séparées sont `p9_t5_migrate`,
`p9_t5_http`, `p9_t5_llm` et `p9_t5_tools`.

L'essai de réservation utilise deux autres copies de l'historique,
`p9_t5_after` en 009 et `p9_t5_before` en 008. Après contrôle du
drainage, trois lignes techniques obtiennent 33, 34 et 35 dans la
génération à retirer. Le cache de séquence réserve aussi 36 et 37.
L'exécuteur lit les plafonds 37 et 32. Sur la copie 008, deux
réservations de 37 laissent la prochaine valeur à 38. Les cinq
numéros sont absents et toute insertion explicite sur chacun d'eux
échoue, avant et après six nouvelles lignes numérotées de 38 à 43.
Les 32 lignes initiales restent présentes. Ce test SQL vérifie
l'exclusion et le rejeu. La répétition avec les lecteurs et les
naissances réelles de la recette intégrée relève de V16.

### T5 · Vérifications de la bascule

V02 a détecté un index historique de portée trop large lors du
contrôle en lecture. La vérification inclut à présent cet index
et teste la dérive lors du rejeu. Seul un worker interne autovacuum
est exclu du décompte des connexions à drainer. Les deux installations
`p9_009d_a` et `p9_009d_b`, la montée `p9_009d_upgrade` et l’historique
`p9_009d_hist` confirment les inventaires et la conservation des données
après deux passages. V02 passe en 134,28 s sur Windows et en 147,95 s
sur Bookworm avec PostgreSQL 18 et le transport direct de recette.
Ce dernier vérifie la destination et le nom de la base. Il ne nécessite
aucun montage du socket Docker dans le conteneur de validation.

Les quatre copies dégradées de la base 009 ont chacune une seule dérive.
Elles perdent la colonne de possession, le déclencheur de réservation,
l’interdiction de notification de `natal_basic` ou la révision 009.
Sur chacune, le calculateur, l’API de lecture et le worker refusent de
démarrer. Sur la base conforme, les neuf contrats actifs ou bêta
servis correspondent au catalogue versionné et interdisent Mercure.
Les deux profils de la révision 2 ont leurs douze domiciles respectifs.

Le contrôle du thème G a révélé une chaîne de huit objets que le schéma
limitait à sept. Sa borne de onze accepte les dix corps et le premier
retour sur un objet déjà visité. Le diagnostic d’un fichier Swiss absent
identifie le fichier autorisé sans publier le chemin de l’hôte.
Les blocs V03 à V11 sur Windows donnent respectivement 17, 11, 12, 15,
72, 18, 26, 34 et 27 succès pour les suites ciblées, dont les cas courts
de V09. En complément de V04, la CLI et le serveur donnent huit égalités
JSON strictes sur B avec les deux écoles, les deux modes et un rejeu
pour la même identité. Une autre clé crée un autre thème même si ses
faits sont identiques. Les exemples minimal et parisien et les sept
demandes simplifiées passent la validation des schémas. La réponse
parisienne a été recalculée par la CLI en niveau riche.

Le premier worker de recette en mode debug a dépassé la taille de pile
lors d'une génération. L'attente de cette opération passe par un futur
alloué sur le tas. La reprise a eu lieu après expiration du jeton.
Le rattachement des explications exigeait aussi de créer l’audit
avant la première trace. Sur `p9_t5_e_live`, 99 traces renvoient à
13 audits, sans trace orpheline. Les 14 jobs sont terminés. Le double
est le seul fournisseur disponible. Les copies de recette remappent
les deux produits et les cinq profils de lecture vers ce double.

Pour rejouer, utiliser le bloc 13 et le hub de T4 sur une base 009.
V13b donne 41 succès et V13c 62, dont les quinze contrôles de jobs.
Le seul outil ignoré est l’export manuel de schémas. Les scripts
`test_integration_jobs_e2e.ps1` et `docker_compose_smoke.ps1` vérifient
la lecture simplifiée et la lecture complète. Les six scripts
`test_horoscope_*_fake.ps1` créent chacun un thème pour leur propre
demandeur puis soumettent un job. Dans `test_natal_simplified_calculator.ps1`,
le cas `bounded_approximate_window` avec `-RequireWindowProgress` et des
blocs de une seconde termine en deux réponses 202 puis une 200.

Pour la naissance de Paris le 15 juin 1990 à 14 h 30, un chapitre
de la lecture de base dispose d'une seule preuve admissible. La
passerelle annonçait la lecture disponible malgré l’échec. La recette
attend désormais une 502 sans motif interne. Le double ne complète
jamais avec des preuves extérieures au chapitre. Le cas positif de base
utilise le 2 janvier 1990 à 03 h 04 min 05 s. L’inspection conserve
la naissance de juin pour le contrôle des horoscopes. En semaine du
14 juin 2026, la sélection quotidienne compte 4, 3, 4, 0, 1, 1, 1
relations. Le 17 reste visible sans preuve ni intensité en niveau
de base. Le niveau gratuit ne publie aucune chronologie. Le premium
retient quatre preuves sur ses quatre instants du 17.

V14 relève 57 chemins après retrait, aucun dans les scripts.
Les occurrences restantes distinguent les projections internes
des enveloppes, les refus d’anciens contrats et les données de
comparaison historiques. Les neuf alias du calculateur sont supprimés.
Les clients utilisent les modules de calcul ou les contrats partagés.
Les quatre parcours de la passerelle de recette, les consommateurs
PowerShell et les tests de l’interface de service complètent le
contrôle de compilation du workspace. Le contrôle JavaScript exécute
84 assertions hors navigateur. La recette couvre les appels factices,
sans génération distante ni activation d’un service externe.

Le rejeu avec deux compilations différentes a montré un écart de code
sur les deux dates invalides simplifiées. Le calculateur active directement
le dialecte 2020-12 du validateur pour que le traitement des dates ne
dépende plus de la présence des autres composants. Le test exige 400
et `WINDOW_BAD_REQUEST` sur les deux dates et 422 sur un fuseau invalide.
La passerelle récupère le schéma de lecture Draft 7 via les contrats
natals partagés. V01 interdit de l’intégrer directement à la passerelle.

### Première correction · Reprises des demandeurs

Sur la copie `p9_t5_g_live`, utiliser le catalogue de l’API,
l’exemple de `natal_simplified` et un intervalle de vingt secondes
le 1er janvier 2000, à partir de midi UTC. Régler les blocs à une
seconde. Trois travaux du même propriétaire ont été soumis avec
des clés distinctes. Sous verrou du job et après le premier bloc,
avancer dans la copie les échéances d’inactivité de 25 puis de 49
heures pour les deux premiers travaux. Pour le troisième, changer
la version du moteur dans l’état de la fenêtre. La consultation
authentifiée du job donne HTTP 200 et le statut `failed` dans les
trois cas. Les codes `WINDOW_EXPIRED`, `WINDOW_NOT_FOUND` et
`WINDOW_VERSION_CHANGED` indiquent de soumettre une nouvelle demande.
Le compteur des générations ne change pas. Les deux marqueurs conservés
ont une seule portée propriétaire et deux paires clé et secret distinctes.

Avec la même clé technique du calculateur et seize fenêtres reçues
au nom d’un premier demandeur, une nouvelle fenêtre donne 429 pour
ce demandeur et 202 pour un second. La reprise de la première clé
avec le second secret donne 403. Avec le premier secret, elle termine
en 200. La portée de calcul et les compteurs SQL utilisent la même
distinction. Pour les jobs, l’empreinte stable du propriétaire est
transmise uniquement au calculateur pour la fenêtre. Chaque job
garde son propre secret de reprise.

Les six notes d’horoscope servies imposent `chart_calculation_id`.
Le contrôle suit le lien du schéma de chaque service, vérifie la
clé obligatoire, le refus des propriétés supplémentaires et l’absence
de `birth_data`. L’interface de recette vérifie chaque progression,
avec conservation du corps, de la clé et du secret sur 300 réponses
intermédiaires et la réponse terminale. Le test HTML exécuté par
Node avec un transport simulé donne 86 assertions.

Une inspection simplifiée exacte sans lieu échouait à cause d'un
libellé de lieu nul. La passerelle omet le libellé absent. Pour le
3 novembre 2024 à 01 h 15 à New York, les deux décalages −04 et −05
rendent chacun un ciel d’une seconde, respectivement aux secondes
Unix 1730610900 et 1730614500. Pour l’intervalle approximatif
[01:15:00, 01:15:03[, les deux passages donnent six secondes au total.
Le script de reprise accepte sur la passerelle le contrat de progression
natal public, vérifie le chemin de reprise et termine en cinq réponses
202 et une 200, sans lecture générée. Le contrôle direct du calculateur
conserve le contrat interne et redonne trois secondes sur le témoin
UTC. Dans la copie isolée, quatorze jobs ont terminé avec succès et
seuls les trois refus provoqués ci-dessus sont en échec. Aucune des
118 traces des 18 audits concernés n'est orpheline.

Les deux consommateurs comparent l’intervalle civil, le fuseau et
l’instant quand il est connu. Les données d'un autre jour sont refusées
avant toute rédaction. Le test d’audit concurrent bloque la lecture de
la génération pendant que la base enregistre la protection et l’audit
dans une transaction. La consultation en cours et la suivante donnent
toutes deux 404. La vérification des réservations et les lectures du
parent et des lignes associées partagent un instantané en lecture seule.

### Deuxième correction de P9 · Fenêtres

La première progression peut être validée par le calculateur alors que
le worker n'a pas encore enregistré son curseur. Dans cet intervalle,
la prise suivante peut rencontrer un marqueur expiré ou invalidé.
Le client vérifie le couple statut et code de la réponse du calculateur
pour le travail de fenêtre. La restitution au propriétaire se limite
aux diagnostics autorisés et à l'action de soumettre une nouvelle
demande avec une nouvelle clé.

Le calculateur et les deux consommateurs utilisent la même union
d'intervalles UTC issue de la demande civile. L'utilitaire pur
`astral_time_window::civil` trie et fusionne les secondes admissibles.
Le calculateur reste responsable des plafonds de profil et des causes
de frontière. Les consommateurs comparent tous les segments, les
secondes extrêmes et le total. La somme fournie seule laissait passer
une fenêtre de trois secondes amputée de sa seconde centrale.

Sur Windows et Bookworm, les 24 contrôles de V12 et les 16 de V13a
passent. Le bootstrap de V02 prend respectivement 144,33 et 136,46 s.
Sur Windows, V09 donne 26 succès et la bibliothèque d’intervalles en
donne 19. Les huit égalités strictes du témoin B entre CLI et HTTP
couvrent les deux écoles, les deux formats et la relecture. Les douze
démarrages sur quatre copies divergentes sont refusés. Les neuf services
publiés et les six liens d’horoscope restent cohérents. Sur la copie
`p9_t5_h_live`, 15 jobs terminent et cinq refus sont provoqués, dont les
deux pertes du premier bail. Aucun job en attente. Les 98 traces liées
à 13 audits ne comptent aucune trace orpheline. La relecture signale
toutefois un verrou intermittent lors d'une annulation en cours de
transaction dans le test sur le même pool.

### Troisième correction de P9 · Connexion du worker

La prise et les mutations du bail réservent une connexion pour leur
transaction. Tant que le client n’a pas reçu la confirmation de fin,
un abandon entraîne la fermeture de cette connexion. Les validations
réussies rendent la connexion réutilisable, y compris en l’absence de
job à prendre. L’annulation pendant le démarrage de la transaction est
couverte sans attendre que le pilote renvoie un objet transaction.

Les pauses du relais de test sont distinctes. Une autorisation de
reprendre après une annulation ne peut plus débloquer la pause suivante.
Le test contrôle la disponibilité du job depuis une connexion indépendante
avec `FOR UPDATE NOWAIT`. Le worker suivant utilise le même pool et
doit prendre le job en un seul essai. Un deuxième témoin interrompt une
écriture en attente d'un verrou de ligne.

### Quatrième correction de P9 · Ouverture des transactions

Les six transactions explicites de l’infrastructure LLM utilisent
`TransactionConnection`. Chaque retour normal confirme la fin de la
transaction, y compris les refus d’audit qui terminent par une annulation
SQL. Une interruption avant cette confirmation écarte la connexion.
La configuration des pools applicatifs reste inchangée.

Dans le test `cache_cancellation`, la réserve de connexions du worker
est volontairement limitée à une connexion. Le test démarre l'écriture
du cache, puis suspend le traitement avant qu'il lise la confirmation
d'ouverture. Une seconde connexion observe dans `pg_stat_activity`
la requête `BEGIN` et la transaction ouverte. Après abandon, le test
contrôle le remplacement du processus PostgreSQL associé, l’absence
de fait écrit et la disponibilité immédiate du job. Il vérifie aussi
que les fins normales du traitement réutilisent la connexion saine.

Sur l'arbre `8574b259`, la relecture indépendante conclut CLEAN.
La recette Windows vérifie V01 (58), V12 (24), V13a (16), V13b (46),
V13c (67), les bases des chapitres (12), le client (5) et la bibliothèque
de temps (19). Sur Linux Bookworm, V12 (24), V13a (16) et V13c (67)
donnent les mêmes résultats. L’exporteur manuel de schémas reste inactif.
Les suites de jobs utilisent Mercure et une base par campagne. Le test
de traduction du cache de la cible `natal_explanation_persistence_db_tests`
est lancé explicitement avec `--ignored`. Il passe sur les deux plateformes
sur des copies vierges de la révision 009. La copie Linux ayant déjà
servi aux scénarios d’intégration refusait l’admission au démarrage
de ce test complémentaire. Ne pas réutiliser cette copie pour un bootstrap.

Sur C3 avec le nouveau test, le même processus PostgreSQL reste attaché
après interruption. Sur C4, les dix répétitions du test du cache passent.
Les cinq répétitions des scénarios de fenêtre rendent les 25 diagnostics
attendus en 2,183 s au maximum par job, du dépôt à l’état terminal.
La recette par processus sur `p9_t5_j_live` retrouve 14 jobs terminés,
les cinq erreurs provoquées (deux expirations, deux changements de
version et une absence) et aucune trace orpheline sur 98.
Les douze refus de démarrage, les deux écoles, les huit comparaisons
CLI et HTTP, le contrôle d'accès et les six horoscopes restent vérifiés.
Les quatre processus locaux sont arrêtés et aucune demande ne reste
en file. Aucune activation d’une cible de diffusion.

## Calcul astrologique · P8 · Faits et interfaces

Avancée — La CLI et l’API livrent les mêmes vingt aspects et les mêmes faits pour B.
Blocage — Aucun sur P8 après deux corrections et la revue CLEAN.
Décision — Préserver toutes les relations dans le bloc de faits, même en mode compact.

V00 sur `main@c6dcaf7` donne un arbre propre et les seules compositions
de recette du plan. Aucune instance Astral de développement n’est en
service. Les copies PostgreSQL 18.7 `p8_baseline`, `p8_facts`,
`p8_facade` et `p8_tests` reprennent `p6_c0r_a` en révision 006 dans
le conteneur de P5. Le contrôle préalable trouve les deux profils
de la version 2 avec quatorze objets chacun, douze maisons, douze
signes, quatre exclusions simplifiées et les profils de projection
`compact`, `standard`, `rich` et `expert`. Les fichiers temporaires
de cette vague sont réservés sous `tmp_target/p8-*`.

### Avant modification des réponses

Sur la base de départ vide en calculs, la commande CLI `--engine`
du bloc 4 en niveau `compact` produit le thème B le 1er janvier 2000
à 12 h UTC en Placidus, à Paris. La table des positions contient
quatorze lignes, celles des cuspides et des aspects respectivement
douze et vingt-deux. La réponse ne contient pas de bloc `facts`.
Les douze signaux de l’audit comportent deux relations, Soleil–Saturne
et Soleil–FC. La projection compacte garde le seul trigone Soleil–Saturne
dans ses aspects majeurs. Les contrôles candidats doivent comparer les
paires admissibles de chaque profil à la réponse et à la persistance.
Le nombre historique de vingt-deux ne constitue pas un seuil.

### Organisation de la recette

Les autres copies de la même base 006 sont `p8_t1`, `p8_http`,
`p8_contracts`, `p8_http_tests`, `p8_cli`, `p8_validation_c0` et
`p8_linux_c0`. La recette distingue les quatre lignes d’exclusion
du profil simplifié, les trois motifs de limitation, les six niveaux
de précision des entrées et les quatre périmètres calculables.
Deux périmètres possèdent les mêmes indicateurs de géométrie
angulaire. Leur ordre de lecture ne définit pas le produit.

Pour provoquer la panne du rendu sans altérer la base publiée, la
recette de lecture utilise un schéma temporaire prioritaire propre à
ses connexions. Seule la table des libellés de sélection y est vide.
Le test client reçoit exclusivement le JSON. Il reconstitue les
relations en parcourant les dictionnaires, pendant qu’un autre
contrôle compare les valeurs aux tables et aux règles du profil.

### T1 · Faits avant sélection

Sur B le premier passage des quatre scénarios V11 trouve vingt
aspects pour chaque école. L’énumération indépendante des paires et
les comparaisons des positions, aspects et cuspides à la relecture
passent dans les deux cas. À paramètres identiques, compact et expert
livrent les mêmes faits et des sélections différentes. Deux clients
reçoivent deux identifiants distincts et ne peuvent pas réutiliser
le thème de l’autre. Sans libellés de rendu, la lecture des faits
réussit et la projection échoue. En simplifié exact, le retrait du
lieu produit une grille géocentrique d’une seconde sans angles.

Le rapprochement par extrémités et type d’aspect entre les deux
bases explique le passage de 22 à 20 sur B. Les deux écoles ont
les mêmes seuils pour ces quatre paires. Les valeurs sont arrondies
ici après comparaison.

| Paire et aspect | Orbe mesuré | Limite du profil | Changement |
|---|---:|---:|---|
| Pluton et Uranus, sextile | 3,3544° | 2° | Retrait |
| Mercure et Ascendant, trigone | 5,1127° | 5° | Retrait |
| Mercure et Descendant, sextile | 5,1127° | 4° | Retrait |
| Soleil et Mercure, conjonction | 8,479639° | 10° | Ajout |

### T2 · Contrat du routeur candidat

Les deux familles de chemins du calculateur partagent le même
traitement. Le chemin de faits seuls est réservé à
`POST /v1/internal/calculations/natal/facts`. Une clé technique est
nécessaire. Le branchement de recette est `app::build_candidate_app`
avec le même `AppState`. La bascule des clients relève de P9.

| Échange | Forme convenue |
|---|---|
| Entrée natale | `request_contract_version` vaut `astro_engine_request_v2` pour le complet et les faits seuls, ou `astro_simplified_natal_request_v2` pour le simplifié. `calculation_type` distingue `natal` de `synastry`, reconnu mais indisponible. `request` contient le `CandidateRequest<CandidateBirth>` de P2. `projection_level`, `language_code` et `location_label` sont facultatifs. Les défauts de lecture sont `standard` et `fr`. Le simplifié précise `selection.interpretation_profile_code` à `natal_simplified`. |
| Instant natal | Réponse de façade T1 avec `response_contract_version` à `astro_engine_response_v2` ou `astro_simplified_natal_response_v2`. La route de faits seule livre directement le bloc `natal_facts_v1`. |
| Fenêtre | 202 porte `contract_version` à `calculation_progress_v1`, `status` à `progress`, le curseur, le total, `resume` et `resume_instruction` pour le même chemin. Le 200 associe `response_contract_version` de la route, `status` à `complete` et `result` de P6. La route de faits emploie la version complète pour cette fenêtre. |
| Entrée horoscope | `contract_version` vaut `horoscope_calculation_request_v2` ou `horoscope_period_calculation_request_v2`. `selection` porte le choix de P2 et `request` le plan construit en P7. Transférer `house_system_code` dans le champ `house_system` de l’enveloppe, obligatoire pour le quotidien Premium. En quotidien, `offsets` peut expliciter les décalages en secondes par créneau. |
| Sortie horoscope | `contract_version` vaut `horoscope_calculation_response_v2` ou `horoscope_period_calculation_response_v2`. `facts` porte la vue intégrale de P7 et `projection` la sélection de la période ou du jour demandé. |

La recette de reprise utilise le 3 novembre 2024 à New York. L’heure
annoncée est 01 h 15 avec décalage explicite de −14 400 s. Les trois
secondes civiles à partir de cette heure apparaissent deux fois. La
base conserve deux segments, le test traite deux secondes par bloc.
Les curseurs 2 et 4 correspondent à deux réponses 202. Le second
routeur relit la progression après le premier bloc. Le résultat à six
secondes est comparé à celui d’un seul bloc. Entre les deux premiers
appels, une reprise avec un secret incorrect est refusée en 403 et
un changement de niveau éditorial avec le bon secret en 409. Le
curseur reste à 2. Ce parcours couvre le complet, les faits seuls et
le simplifié.

Les contrôles ont relevé des écarts entre sérialisation et schémas
pour le contexte des corps sans angle, les signes sans longitude
ponctuelle et les champs de résolution de période. Le client de test
vérifie directement les sorties de façade avec les mêmes schémas que
ceux publiés. Le registre assemble les références dans le document
servi sans appel réseau. Les erreurs de validation de sortie sont
localisées par chemin sans journaliser les données de naissance.

V11 après T2 passe sur Windows avec deux tests de régression et
dix-sept scénarios de faits en 51,50 s hors compilation. Les douze
créneaux de Paris et les douze de Sydney sont contrôlés par les
deux chemins. Chaque créneau comporte quatre angles locaux. Les
longitudes géocentriques et les relations au thème natal restent
identiques. Les 26 tests V09 passent encore après la liaison des
paramètres de l’enveloppe à la reprise. V01 passe sur toutes les
cibles du workspace et les 57 tests de gouvernance.

### T3 · Comparaison des interfaces

Les contrôles indépendants utilisent cinq copies 006 supplémentaires
dans la même recette. `p8_b_api` et `p8_b_cli` permettent de comparer
les identifiants attribués dans le même ordre. `p8_cli_err` et
`p8_noswiss` isolent les refus. `p8_windows_c0` est réservée à la
validation indépendante. La version historique par défaut exclut
les profils de calcul. La CLI doit donc identifier la révision
publiée qui porte l’école demandée.

La lecture des publications retrouve la révision 2 pour les deux
écoles. Une version fournie explicitement doit correspondre. Les
profils d’interprétation et de prévision ne choisissent jamais
l’école. La découverte distingue les systèmes présents en base de
ceux calculables. Elle donne par corps et par date les résultats
des sondes, sans déduire une couverture continue de quelques instants.

V04 sur B, niveau expert, sans filtrer les identifiants ni arrondir
les nombres, donne zéro différence après décodage JSON. Le test
`p8_v04_export` avec `ASTRAL_V04_EXPORT=1` conserve les quatre
sorties Axum sous `tmp_target/p8-api-*.json`. Sur la deuxième base
vide, exécuter `--engine` puis `--facts` en école traditionnelle
puis moderne, et répéter dans le même ordre. Les deux passages CLI
correspondent aux réponses HTTP. Le thème 1 est traditionnel et
le 2 moderne. Les faits seuls sont identiques au bloc embarqué
dans chacune des six réponses complètes.

Sur une troisième base vide, les deux modes refusent les douze cas
suivants avec code de sortie 1, stdout vide et motif sur stderr.
École ou précision absente, heure double ou inexistante, zone
inconnue, latitude hors limites, système inconnu, version 1,
date de 1750, Placidus à Tromsø, borne isolée et synastrie.
Aucune clé ni secret témoin ni adresse de connexion dans les sorties.
Les nombres de thèmes et de fenêtres restent à zéro après 24 refus.

Sur `p8_validation_c0`, une première fenêtre de 901 secondes atteint
son terme en cinq écritures. L’arrêt prévu à 900 n’est pas observé
car le budget de temps réduit aussi les blocs. Pour l’essai de
reprise, surveiller la première écriture strictement intermédiaire
de la nouvelle demande. La CLI `--facts` est interrompue au curseur
230, révision 1, sans résultat sur stdout. Un mauvais secret donne
`WINDOW_FORBIDDEN` et le même curseur. La reprise explicite avec
les trois valeurs d’origine termine à 901, révision 5. Deux lectures
terminales, chacune de 562 756 octets, donnent le même JSON sans
message sur stderr. Aucun thème ponctuel n’est créé.

Pour reproduire cet arrêt, reprendre l’entrée B en précision
`approximate`, début le 1er janvier 2000 à 12 h UTC, fin exclusive
à 12 h 15 min 01 s. Fournir `ASTRAL_CLIENT_ID`,
`ASTRAL_IDEMPOTENCY_KEY` et `ASTRAL_WINDOW_RESUME_SECRET` dès
la première invocation, puis `ASTRAL_WINDOW_RESUME=true` à chaque
reprise. Utiliser une nouvelle clé et un secret aléatoire de 16
octets en hexadécimal pour chaque essai indépendant.

### Contrôles de clôture

La revue indépendante est CLEAN sur l’arbre
`29e9b4f070f59517383a0e079e67b6e3db32f3bc` après deux corrections.
Les essais directs utilisent les copies `p8_c2_*` de la révision 006.
Le [rapport de calcul](reviews/astral_calculator_refactor/REV-CALCUL-P8.md)
décrit les cinq incidents, l’admission concurrente et les erreurs
de capacité. La [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P8.md)
détaille le périmètre, la séparation du rendu et les mesures de taille.

| Bloc du plan | Windows | Linux Bookworm x86-64, Rust 1.95 |
|---|---|---|
| V01 | Compilation du workspace et 57 tests de gouvernance | — |
| V04 | 4 sorties B, 15 tests avec Swiss et 12 sans Swiss | — |
| V05 | 12 | 12 |
| V06 et V07 | — | 27 et 72 |
| V08 | 21 | 21 |
| V09 | 26 | 26 |
| V10 | — | 45 |
| V11 | 27 et 1 vérification HTTP sans Swiss | 27 |

Un tiret indique un bloc non rejoué sur cette plateforme pour cette
correction. Les commandes sont celles du plan, avec `--release` sur
Linux. Les trois suites V08, V09 et V11 Linux prennent 31,57 s,
34,02 s et 74,02 s hors compilation. Les deux premiers essais V08
Windows ont rencontré un verrou de l’exécutable pendant les essais
CLI. La relance après libération a exécuté les 21 tests avec succès.
Les comparaisons CLI sur les deux bases vides retrouvent zéro écart
à la création et à la relecture. Le passage de la première à la
deuxième correction ne change aucune des quatre réponses de B
lorsque le catalogue de rendu est complet. Le routeur candidat
reste séparé jusqu’à la migration coordonnée de P9.

## Calcul astrologique · P7 · Horoscopes

Avancée — Les deux réponses Premium de recette passent de 500 à 200.
Blocage — Aucun sur P7 après deux corrections et la revue CLEAN.
Décision — Évaluer les trois corps et les deux cadres de relations à chaque instant.

V00 sur `main@25292d5` confirme l’arbre propre après P6, les seules
compositions de recette et l’absence d’instance locale de développement.
Les copies de PostgreSQL 18.7 sont en révision 006. `p7_baseline` reprend
les 32 thèmes de `p6_c0r_hist`. Les copies `p7_plan`, `p7_transits`,
`p7_vues`, `p7_local` et `p7_swiss` proviennent de `p6_c0r_a`.
Les journaux temporaires sont rangés sous `tmp_target/p7-*`.

### Avant modification des calculs

Les trois scénarios HTTP de diagnostic reprennent le thème B de la base
historique, identifiant 5 en Placidus, né à Paris le 1er janvier 2000
à 12 h UTC (48,8566° N, 2,3522° E). Le 7 juin 2026 à 09 h, 15 h et
21 h UTC, le quotidien annonce les maisons VII, V et II. À midi le
profil gratuit annonce VI. Il s’agit à chaque fois du secteur local
du moment. Le véritable secteur de naissance est XII. Deux créneaux
de même code à 04 h et 12 h reçoivent HTTP 200 et le deuxième reprend
le premier instant.

La semaine du 7 au 13 juin à midi à Paris annonce sept fois Taureau,
soit deux signes lunaires justes. Le 7, l’ordre inverse des instantanés
fait passer le secteur du carré Mars–Uranus de IX à I. Les deux demandes
Premium à Paris et Sydney renvoient 500, la réponse produite étant
incompatible avec le schéma qui exige `local_chart`.

### Données et calcul témoin

Les six services et seize créneaux sont présents dans le catalogue.
Les deux profils de balayage prévoient un midi ou quatre instants par
jour. Les trois corps actifs sont la Lune, Vénus et Mars. Chaque école
dispose pour les cinq aspects majeurs de cinq règles entre objets du
ciel et de quinze règles orientées du ciel au natal.

Une énumération distincte du calculateur interroge Swiss Ephemeris
2.10.03 avec les fichiers de recette et contrôle le drapeau de source.
Elle convertit chaque instant par `utc_to_jd`, utilise UT1 et mesure les
arcs semi-ouverts des cuspides Placidus de B. Elle teste séparément les
trois paires du ciel et les 42 paires orientées vers les quatorze cibles
natales. Elle retient la règle applicable de priorité maximale du jeu
chargé pour chaque aspect. Ce contrôle est indépendant du code de
sélection Rust et partage ses éphémérides.

| Date de juin 2026 à 10 h UTC | Lune en degrés | Signe | Aspects vers le natal | Paires du ciel en aspect |
|---|---:|---|---:|---:|
| 7 | 334,855792 | Poissons | 2 | 0 |
| 8 | 347,634938 | Poissons | 3 | 0 |
| 9 | 0,804363 | Bélier | 7 | 0 |
| 10 | 14,423380 | Bélier | 4 | 0 |
| 11 | 28,522405 | Bélier | 5 | 1 |
| 12 | 43,086892 | Taureau | 3 | 0 |
| 13 | 58,045008 | Taureau | 1 | 0 |

Le 7 à 10 h UTC, Mars à 44,496675° transite la I et forme un carré
avec Uranus natal à 314,809187° en XI. L’écart à 90° vaut 0,312512°.
Les deux écoles donnent les mêmes comptes sur cette semaine, soit
25 relations orientées et une relation entre corps du ciel.

Sur les 28 passages du profil Premium, le même témoin indépendant
compte 97 relations orientées et trois aspects du ciel par école.
En heure de Paris, Mars et la Lune sont en sextile le 8 à 06 h. La
Lune et Vénus sont en trigone le 9 à 00 h puis en carré le 11 à 12 h.
Le 12 à 18 h et le 13 à 00 h et 06 h, les deux collections sont vides.

Les douze instants du profil local du 7 juin sont les heures impaires
en UTC. Pour Paris et Sydney (33,8688° S, 151,2093° E), le témoin
dénombre 42 aspects au natal par lieu et aucune paire du ciel en aspect.
La comparaison des trois corps aux quatre angles locaux donne onze
activations à Paris et neuf à Sydney.

### Construction et comparaison des instants

Le service vérifie la portée, l’école, la révision, le thème stocké et
les éphémérides avant de charger le catalogue. Le plan civil vérifie
les lignes de créneau, dates, références locales, décalages et instants
UTC. Les heures de la lacune de mars à Paris sont rejetées. Les deux
occurrences de 02 h 30 en octobre exigent un décalage explicite et
désignent deux instants distincts. Inverser les instantanés et les dates
du profil de quatre passages par jour préserve les 28 instants.

`astrology/transits.rs` indexe les positions, vérifie la partition
natale et calcule les deux collections avec les règles de P4. Les quatre
tests de relations sur `p7_transits` comparent les deux ensembles dans
les deux sens à une énumération indépendante. Ils vérifient également
les lignes manquantes, les doublons et l’effet d’une limite resserrée.
La règle de sélection d’un texte n’intervient pas dans ces opérations.

Les contrôles complets disposent des bases de recette `p7_validation_c0`,
`p7_linux_c0`, `p7_fix_c1` et `p7_local_http`, copies isolées de
`p6_c0r_a` dans le même conteneur. Les tests de calendrier, de transits,
de vues et de géométrie locale relèvent de la cible V10 commune.

### Résultats des vues

Sur `p7_vues`, le test des deux écoles retrouve la Lune en XII à
09 h, 15 h, 21 h et au midi gratuit. Les sept signes à midi Paris,
les 25 transits, la paire du ciel et le carré Mars I vers Uranus XI
correspondent au témoin. La semaine de 28 passages rend 97 transits
et trois relations du ciel. Les positions et les deux ensembles de
relations sont comparés avant la sélection. L’inversion des créneaux
et des instantanés ne change pas les faits sérialisés.

La projection conserve les deux sens de la maison. Pour le carré,
`natal_house` sur la relation désigne le secteur XI de la cible Uranus.
Le secteur I de Mars apparaît dans les positions du ciel rapportées
aux cuspides natales et dans les activations de maisons. Le champ
`moon_context` ne prend ses valeurs que sur la position de la Lune.
Une éventuelle tonalité de lecture ne crée aucune relation.

### Géométrie locale de référence

La [fixture Swiss](../tests/fixtures/calculation/horoscope_local_swiss.json)
utilise les douze heures impaires du 7 juin en UTC. Une seconde extraction
avec la même bibliothèque vérifie 228 valeurs par lieu et système,
soit douze cuspides, quatre angles et trois longitudes sur chacun des
douze créneaux. L’écart maximal entre les deux extractions est nul
sur les 684 valeurs. Il s’agit du contrôle de la fixture. La preuve
d’intégration porte sur les résultats du calculateur confrontés à ces
valeurs et à l’énumération distincte des relations.

| Lieu et système | Activations attendues de 01 h à 23 h UTC | Total |
|---|---|---:|
| Paris, Placidus | 0, 0, 4, 0, 1, 2, 0, 2, 2, 0, 0, 0 | 11 |
| Sydney, Placidus | 0, 2, 2, 0, 0, 1, 2, 0, 0, 0, 0, 2 | 9 |
| Paris, signes entiers | 0, 0, 4, 0, 1, 2, 0, 2, 2, 0, 0, 0 | 11 |

Les dix tests candidats de `calculation_horoscope_tests` passent sur
Windows. L’adaptateur Axum de recette transmet les deux requêtes
Placidus au calculateur réel et les réponses HTTP 200 respectent le
schéma des créneaux. Le test exige moins de 10⁻⁷ degré d’écart pour
chaque coordonnée comparée à Swiss, avec égalité des secteurs et des
relations. Il vérifie les 42 aspects au natal par lieu et l’invariance
de l’ensemble natal et géocentrique. La domification en signes entiers
est exercée directement. Le lieu absent, le système inconnu et Placidus
à la latitude de Tromsø sont refusés. Ces essais utilisent le candidat
avant son raccordement au routeur de P8.

Rejouer les blocs 1 et 10 du [plan](cadrage/plan-corrections-calcul-astrologique.md)
depuis la racine. Définir `DATABASE_URL` vers une copie 006 isolée,
`ASTRAL_CALCULATION_TEST_DATABASE` au nom exact de cette copie,
`ASTRAL_CALCULATOR_SCHEMAS_DIR` sur `contracts/calculator` et
`ASTRAL_EPHEMERIS_PATH` sur les copies des fichiers Swiss. Les
[constats de revue](reviews/astral_calculator_refactor/REV-CALCUL-P7.md)
et les [frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P7.md)
portent sur la même vague.

### Contrôles de la première révision

Sur `4b871ae`, le validateur Windows exécute la compilation de toutes
les cibles en 23,17 s, les 57 tests de gouvernance en 34,40 s et les
deux commandes V10 en 4,46 s et 66,77 s, compilation et attentes Cargo
comprises. Les quatre cibles V10 comptent 7, 1, 22 et 10 succès.
Une archive de cet arbre donne les mêmes 40 succès sous Linux x86_64,
Rust 1.95 Bookworm en mode release. Les deux suites HTTP prennent
32,50 s et 4,59 s hors compilation. Les régressions Windows V06, V07,
V08 et V09 courte donnent respectivement 26, 72, 21 et 26 succès sur
`p7_regression`. Aucun saut. Ces contrôles ne couvrent pas encore
les deux cas civils révélés par la revue.

Les copies de correction et de validation `p7_fix_c1`,
`p7_validation_c1` et `p7_linux_c1` reprennent la même base 006.
Le conteneur éphémère Linux emploie les volumes de compilation de P3,
la copie Swiss de P6 et le réseau isolé de P5. Les archives et journaux
de ces exécutions sont dans `tmp_target/p3-p6-p7*`.

La première correction `22aa39f` passe les 57 tests de gouvernance
et 43 contrôles V10 sur Windows, puis les mêmes 43 contrôles sur Linux.
Les deux commandes V10 sous Windows prennent 12,45 s et 68,51 s.
Les deux suites HTTP sous Linux prennent 30,20 s et 4,54 s hors
compilation. La revue demande un contrôle supplémentaire de la fin
de semaine à Juneau en 1867. Les bases `p7_fix_c2`, `p7_validation_c2`
et `p7_linux_c2` sont des copies 006 neuves pour cette deuxième correction.

### Révision validée

Sur `93c6451`, le cas de Juneau se ferme au 19 octobre 1867 à
08 h 57 min 41 s UTC, après la reprise du 18. Le contrôle indépendant
Windows confirme la compilation globale en 23,54 s et 57 tests de
gouvernance en 5,75 s. Les commandes V10 prennent 11,76 s et 74,18 s
avec 10, 1, 22 et 12 succès. L’archive Linux du même arbre donne les
mêmes 45 succès. Les deux suites HTTP y prennent 30,68 s et 5,43 s
hors compilation. Aucun test ignoré. La revue indépendante de cette
révision rend **CLEAN**.

## Calcul astrologique · P6 · Fenêtres d’incertitude

Avancée — Les fenêtres de 50 h aboutissent sur Windows et Linux.
Blocage — Aucun sur P6 après trois corrections et la revue CLEAN.
Décision — Vérifier toutes les secondes admissibles avant de rendre un résultat.

V00 sur `main@9ec45fa` confirme l’arbre propre après P5 et les seules
compositions de recette. Les bases `p6_time`, `p6_agg` et `p6_probe`
reprennent `p5_c1_a` dans le conteneur de P5. Les deux profils en base
autorisent un intervalle civil explicite d’au plus 180 000 secondes.
La révision 005 ne contient pas de table de progression. Les fuseaux
proviennent de la version de chrono-tz embarquée. Les fichiers de recette
locaux de ce lot sont placés sous `tmp_target/p6-*`.

La version précédente réduit une date sans fuseau à deux bornes fixes
et conserve la dernière longitude échantillonnée. Elle ne peut ni
distinguer un aller-retour entre deux échantillons, ni expliquer
une proximité minimale à l’intérieur de la fenêtre.

Les bases `p6_c0_a` et `p6_c0_b` sont créées vides pour 006.
`p6_c0_upgrade` et `p6_c0_bad` reprennent la 005 de `p5_c1_a`.
`p6_c0_hist` reprend `p5_c1_hist` avec les 32 thèmes historiques.
La [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P6.md)
précise la responsabilité de chaque module et les avis préalables.

### Résolution des secondes

La grille conserve des segments UTC semi-ouverts. L’itérateur reprend
au nombre de secondes admises, en franchissant les trous. Le résolveur
parcourt les fuseaux embarqués et ne recontrôle que les secondes encore
absentes de l’union. Le test inverse parcourt les heures civiles et ajoute
les deux instants lorsqu’une heure locale survient deux fois.

Sur Windows, les cinq premiers cas temporels passent en mode test et
en mode optimisé. Les deux dates modernes comptent chacune 180 000
secondes. L’union contient aussi les instants locaux de Juneau en 1860
et de Manille en 1840 qui débordent de la fenêtre historique. Les jours
de 23 h et 25 h à New York, le 30 décembre 2011 supprimé à Apia et
l’intervalle traversant le changement de date et le pli horaire sont
contrôlés séparément. Ces résultats utilisent les conventions historiques
de chrono-tz 0.10.4 et ne certifient pas les usages locaux anciens.

Le répertoire `tmp_target/p6-release` contient la compilation optimisée
Windows. Exécuter le bloc 9 du plan puis, avec les mêmes variables et
la base dédiée, la campagne longue sans filtre.

```powershell
cargo test --release --locked -p astral_calculator_http --test calculation_windows_long_tests -- --test-threads=1 --nocapture
```

### Installation de la progression

Deux installations et deux montées vers 006 aboutissent à 161 tables,
1 884 lignes de départ et 226 clés étrangères. Les 2 467 éléments de
schéma comparés concordent. Les 49 tables historiques contrôlées
conservent leurs données, dont 32 thèmes. La réapplication conserve
les comptes. Une panne injectée avant le commit laisse 005 sans la
table de progression.

Les bases `p6_storage`, `p6_pilotage`, `p6_http` et `p6_long` sont
des copies de `p6_c0_a` pour les contrôles ciblés. Les contrôles
intermédiaires de T1 et T2 sur l’archive Windows `tmp_target/p6-t2w*`
et Linux `tmp_target/p3-p6-t2*` utilisent la révision 005, avec les
bases `p6_time` et `p6_linux_t2`. Le conteneur temporaire
`astral-calcul-p3-p6-t2` reprend les volumes de compilation et
les éphémérides en lecture seule de la recette Linux de P5.

Sur `p6_c0_b`, masquer la table des fenêtres dans une transaction fait
échouer le contrôle final de 006. L’annulation rétablit la table et le
catalogue. Sur l’arbre de T1 et T2 `e30b1d2`, les 12 contrôles courts
optimisés passent sous Windows. Ils comprennent la comparaison au même
instant des faits intrinsèques avec et sans lieu.

Pour isoler le coût des accès aux fichiers dans Docker, le volume de
recette `astral-calcul-p6-ephe` contient une copie de
`tmp_target/p3-ephe` vérifiée par comparaison intégrale. Le conteneur
de copie `astral-calcul-p6-ephe-copy` sans réseau a été retiré en sortie.
Le contrôle `astral-calcul-p3-p6-t2v` utilise le volume en lecture seule,
la base `p6_linux_t2v` et les fichiers `tmp_target/p3-p6-t2v*`.

Les contrôles après adaptation du vérificateur de schéma utilisent les
cinq copies `p6_c0r_*` avec les mêmes origines. Les volumes, données et
contraintes concordent. Les quatre réapplications de 006 ne changent
aucun compte et la panne simulée laisse la cinquième base en 005.
Les bases `p6_validation_c0`, `p6_linux_c0` et `p6_w_c0` reprennent
`p6_c0r_a`. Les archives de recette sont extraites sous `tmp_target`.

### Témoins astronomiques

Sur `e30b1d2` et Linux Bookworm, les 12 contrôles courts et les cinq
contrôles de la campagne longue passent. Le parcours de chaque date
couvre 200 blocs de 900 secondes avec réencodage des agrégats.

| Date sans lieu ni heure | Résultat sur les 180 000 secondes UTC | Durée | Taille maximale de l’agrégat JSON |
|---|---|---:|---:|
| 1er janvier 2000 | Lune en Scorpion de 210,200445° à 235,280805°. L’écart minimal de 0,200445° déclenche l’avertissement. | 99,486 s | 33 042 octets |
| 20 mars 2024 | Soleil des Poissons au Bélier le 20 à 03 h 06 min 25 s. Lune du Cancer au Lion le 19 à 19 h 32 min 44 s. | 101,968 s | 30 621 octets |

Les heures sont en UTC. Les bornes de chaque série d’états sont inclusives.
La longitude solaire déroulée atteint 361,361028° après la traversée de 0°.
Les contrôles de tangence, de retour entre deux heures et de passage
entre deux blocs utilisent des séries déterministes. La mesure de mémoire
du processus HTTP est distincte de la taille des agrégats.

### Rejouer les contrôles de progression

Utiliser une copie PostgreSQL 006 isolée. `DATABASE_URL` doit désigner
cette copie et `ASTRAL_CALCULATION_TEST_DATABASE` doit indiquer son nom
exact, formé du préfixe `p`, du numéro de lot, d’un souligné puis d’un
suffixe de recette. Vérifier `current_database()` et le schéma `public`
avant de lancer les scénarios. Monter le jeu Swiss de recette en lecture
seule sous Linux. Sur Windows conserver une copie indépendante des fichiers.
Les tests de disparition d’une source opèrent sur leur propre copie.

Le routeur de recette ne publie aucune nouvelle route sur l’instance de
développement. Il utilise un appel POST avec le même corps, les mêmes
droits techniques, `Idempotency-Key` et `X-Window-Resume-Secret` à
chaque prise. L’en-tête `X-Window-Resume: true` distingue la reprise
explicite de la première soumission. Le client fournit au moins 128 bits
aléatoires encodés en hexadécimal. Seules les empreintes des éléments
d’accès sont conservées dans la table des fenêtres.

Les limites par défaut sont de 900 secondes candidates et du quart du
délai HTTP par prise, au premier seuil atteint. La capacité native est
de quatre appels au total et d’un par demandeur. Le stockage est limité
à 16 travaux et 64 Mio par demandeur, 256 travaux et 1 Gio au total.
Le délai d’inactivité de 24 h précède une rétention de 24 h du marqueur.
Les paramètres sont ceux de `AppConfig::window_policy`. Le nombre de
prises effectif dépend de la plateforme et de la charge.

La première intégration a révélé six échecs Windows et huit sous Linux
liés aux noms et ports des bases dans les gardes des tests. La gouvernance
a aussi détecté une dépendance de l’application vers un produit. La
[revue du calcul](reviews/astral_calculator_refactor/REV-CALCUL-P6.md)
sépare ces résultats de diagnostic des contrôles du candidat corrigé.
Les bases `p6_fix_c1`, `p6_validation_c1` et `p6_linux_c1` proviennent
de `p6_c0r_a`. Les fichiers des recettes Linux sont rangés sous
`tmp_target/p3-p6-*`, ceux des recettes Windows sous `tmp_target/p6-*`.

### Contrôles de la première correction

Sur `c379041`, V01 passe avec les trois groupes de 11, 18 et 28 tests.
V02 passe en 158,94 s et V09 court passe dans les 23 cas sur chaque
plateforme. La recette Windows en profil test prend 106,54 s et celle de
Bookworm en profil optimisé 20,81 s. Pour le parcours de 901 secondes,
la prise de 900 secondes puis la dernière seconde demandent 15,369 s
et 0,775 s sous Windows, 0,907 s et 0,418 s sous Linux. Sur chaque cible
le compteur de l’adaptateur Swiss passe de 904 à 909 appels, sondes
incluses. Les échantillons de mémoire après le premier bloc sont de
3 928 064 octets privés sous Windows et de 15 474 688 octets résidents
sous Linux. Ces mesures ne sont pas directement comparables.

Le parcours HTTP de 50 h est enregistré dans
`calculation_windows_long_tests`. La recette lui attribue un délai de
300 s par appel pour contrôler les frontières à 900 secondes. Elle relève
la taille de la colonne d’agrégat en base à chaque réponse et la mémoire
du processus au démarrage puis toutes les vingt réponses. Le maximum
des échantillons ne garantit pas la capture du pic entre deux mesures.

La première exécution de ce parcours sur Linux (`e6af600`) atteint
180 000 secondes en 200 appels et 191,182 s. Les 199 réponses de
progression et la réponse complète totalisent 95 729 octets. L’agrégat
stocké occupe au plus 6 798 octets selon `pg_column_size`, avec
16 580 608 octets de mémoire résidente observés. Les essais utilisent
`p6_w_c1`, `p6_linux_c1` et `p6_linux_final1`. Les copies pour la
deuxième correction sont `p6_fix_c2`, `p6_validation_c2`,
`p6_linux_c2` et `p6_w_c2`. Toutes ont pour origine `p6_c0r_a`.

### Révision relue et contrôles de P6

La [revue du calcul](reviews/astral_calculator_refactor/REV-CALCUL-P6.md)
et la [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P6.md)
concluent **CLEAN** après la troisième correction sur l’arbre
`1a7fd8288fc68f0f98e6a3240db204d3bbafb884` de `main`, base `9ec45fa`.
Les quatre bases `p6_fix_c3`, `p6_validation_c3`, `p6_linux_c3` et
`p6_w_c3` reprennent la 006 de `p6_c0r_a`. Les anciens essais Windows
arrêtés en cours de campagne et la première exécution Linux sur montage
hôte ne fournissent aucune preuve de clôture.

| Contrôle sur cette révision | Résultat |
|---|---|
| V01 | Compilation du workspace toutes cibles et 57 tests de gouvernance réussis. Diff vérifié, encodage UTF-8 contrôlé. |
| V02 | 1/1, amorçage et montée de version en 97,24 s sur PostgreSQL 18.7. |
| V05 à V08 sous Windows | 12/12 profils, 26/26 temps et éphémérides, 72/72 géométrie, 21/21 persistance. |
| V09 court | 26/26 sous Windows en 110,81 s, 26/26 sous Linux en 26,81 s. |
| V09 long sous Linux | 6/6 en 356,91 s. Les deux dates sans lieu donnent les mêmes intervalles et extrêmes qu’au tableau des témoins. |

Sur Windows et Linux, le scénario de 901 secondes confirme le premier
bloc de 900 secondes en 904 appels de l’adaptateur puis la dernière
seconde au 909ᵉ appel, sondes comprises. Sous Windows les deux requêtes
durent 18,924 et 1,513 s. Sous Linux elles durent 0,990 et 0,549 s.
Au premier bloc le compteur de quota indique respectivement 34 245 et
34 241 octets. Il inclut les données de suivi. Le stockage physique du
seul agrégat fait l’objet d’une mesure distincte sur 50 h.

Pour isoler le parcours HTTP long, utiliser les mêmes variables et la
même copie du jeu Swiss, avec une base neuve réservée à cette mesure.

```powershell
cargo test --release --locked -p astral_calculator_http --test calculation_windows_long_tests http_fifty_hours_without_location -- --test-threads=1 --nocapture
```

Le parcours HTTP de 50 h sur Bookworm valide les 180 000 secondes en
165,084 s, 199 réponses de progression et une réponse complète. Le total
atteint 96 457 octets transmis, au plus 6 897 octets pour la colonne
d’agrégat et 16 633 856 octets résidents observés pour le processus.

Sous Windows x64 MSVC, le même test HTTP ciblé sur l’archive de
`1a7fd82` termine en 1 660,019 s, avec 96 463 octets transmis, au plus
6 887 octets pour la colonne et 5 451 776 octets privés observés.
Chaque prise avance exactement de 900 secondes. Les 199 réponses 202
ne contiennent aucun fait et le 200 couvre les 180 000 secondes, du
31 décembre 1999 à 10 h UTC au 2 janvier 2000 à 12 h UTC exclu.
G3 est satisfait pour P6 dans les conditions de cette recette. Le temps
de calcul est sensiblement plus élevé sur Windows. Aucun délai global
de service n’est déduit de ces mesures. Le parcours des jobs et de la
passerelle reste à qualifier en P9.

## Calcul astrologique · P5 · Conservation des faits

Avancée — La migration et la relecture des mesures ont été éprouvées sur copies.
Blocage — Aucun sur P5. Les quatre constats ont été fermés à la première correction.
Décision — Vérifier les faits avant écriture et avant toute réutilisation.

V00 sur `main@6421479` confirme un arbre propre et les seules compositions
de recette déjà inventoriées. La copie historique `p4_c1r_hist` contient
32 thèmes, 448 positions, 384 cuspides et 852 aspects. Le champ existant
`calculation_profile_id` référence le profil prédictif. Les deux écoles
de calcul relèvent de la version 2. Les données éditoriales d’objets et
d’aspects vérifiées en P4 relèvent de la version 1.

### Recette isolée

La première base de recette en mémoire approche de sa capacité. La suite
utilise un conteneur PostgreSQL local distinct, `astral-calcul-p5-pg`,
sur `127.0.0.1:56205`, réseau `astral-calcul-p5-net` et volume
`astral-calcul-p5-pgdata` monté sous `/var/lib/postgresql`.
L’image `postgres:18-bookworm` est celle de P1. Les labels
`astral.recette=calcul-p1` et `astral.lot=calcul-p5` identifient la
campagne d’installation et le lot. Aucun service applicatif n’est
associé à ce conteneur. Les fichiers de recette de P5 restent sous
`tmp_target/p5-*`. Le modèle de montée de version reprend la base
004 sans calcul et sa copie historique sur l’instance de recette P1.

Les bases `p5_base` et `p5_historique` ont été restaurées depuis
`p4_c1r_a` et `p4_c1r_hist` par flux `pg_dump -Fc` puis
`pg_restore -1 --exit-on-error`. Les deux annoncent 004 et contiennent
respectivement zéro et 32 calculs.

### Contrats de conservation

L’avis indépendant préalable porte le plafond de T1 de dix à treize
fichiers de production. Les quatre descriptions de tables, la migration,
les requêtes de lecture et d’écriture, les modèles, le dépôt et la
déclaration des ports restent les dix chemins prévus. Le module
`application/ports/candidate_chart.rs` isole le contrat du nouveau
format. `domain/chart_facts.rs` porte la sérialisation des faits et
`infra/db/runtime_queries/projection.rs` contrôle la révision 005.
Le calcul exact, le format des faits et la variante éditoriale ont
chacun leur identité. Les anciennes colonnes numériques restent en place.

Sur PostgreSQL 18, la conversion directe du flottant de B
`280.36892288835134` en `numeric` donne `280.368922888351`. Celle de
`359.99999999999994` donne `360`. Sur les mêmes entrées, la conversion
par le texte décimal complet puis le retour en `float8` retrouve les
deux valeurs d’origine. Ce contrôle isole l’effet de la conversion,
indépendamment des arrondis des anciens calculs.

La lecture initiale et la reconstruction de `6421479` construisent
toutes deux une liste de cuspides vide lors de l’agrégation des signaux.
La reconstruction valide la première transaction avant d’en ouvrir une
seconde pour la projection. Le verrou de l’identité ne couvre donc pas
la seconde écriture. Les clés uniques existantes distinguent les tentatives
par clé et numéro, et les lectures par thème, produit et langue.

### Installation et état de la projection

Les bases `p5_a` et `p5_b` sont créées vides. `p5_upgrade` et
`p5_bad` reprennent `p5_base`. `p5_hist` reprend `p5_historique`.
Les copies de travail `p5_dev`, `p5_schema`, `p5_replay` et
`p5_probe` sont réservées aux essais de la première 005.

Une liaison technique associe la version de calcul au référentiel
éditorial et mémorise le contenu des tables utilisées. Le profil de
calcul conserve sa protection. Deux clés étrangères composites vérifient
la version de calcul avec le profil et avec le référentiel de projection.
Les positions et les aspects conservent leur ordre et leurs attributs
dans une enveloppe contrôlée par rapport aux colonnes du fait.

Deux installations et la montée depuis 004 donnent 160 tables,
1 884 lignes et 226 clés étrangères. Le rejeu sur les quatre bases
installées conserve les comptes. Une panne avant validation conserve
004 sans colonne de version des faits. Les colonnes historiques des
49 tables comparées restent identiques. Les nouveaux champs y sont nuls.

Dans des transactions annulées, changer un poids de signal d’objet ou
retirer un effet d’aspect invalide le référentiel. La liaison publiée
refuse sa propre modification. La première sélection de 22 tables laisse
encore passer la modification du nombre de signaux actifs, d’un libellé
lunaire et d’une qualité d’expression accidentelle. Les bases
`p5_c0_*` reprennent le même protocole après extension du contrôle.

La seconde sélection vérifie 42 tables. Les cinq altérations examinées
rendent la projection indisponible. L’annulation rétablit la disponibilité.
Le jeu d’essai comprend `p5_c0_dev` pour le stockage, `p5_c0_schema`
pour les migrations, `p5_c0_replay` pour les reconstructions et
`p5_c0_probe` pour les perturbations. Le rejeu de 005 sur les deux
installations et les deux mises à niveau conserve les comptes et la
liaison unique. Les 2 424 éléments de schéma comparés, colonnes,
contraintes et index, concordent entre installation et mise à niveau.
L’échec injecté sur `p5_c0_bad` préserve 004.

### Écriture et relecture des mesures

Sur `p5_c0_probe`, les 11 tests du bloc 8 disponibles à la fin de T1
passent. Les deux nouveaux cas du dépôt utilisent un thème B de recette.
Des valeurs artificielles proches de zéro et d’une limite d’orbe isolent
la précision du stockage. La plus petite valeur positive de type `f64`
et le flottant immédiatement inférieur à 4° retrouvent les mêmes bits.
Ce témoin de stockage est distinct des mesures astronomiques de B.

La lecture après validation de la transaction rend les faits dans le même
ordre. La provenance inclut les comptes d’origine. La disparition du
dernier aspect ou de la douzième cuspide est détectée. Une référence
d’aspect invalide à la fin des écritures provoque l’annulation de la
transaction, en-tête compris. Changer la version éditoriale d’une variante
invalide sa lecture sans rendre indisponible l’autre variante.

Pour les blocs 8 et 16, définir `ASTRAL_CALCULATION_TEST_DATABASE` au nom
de la base de recette annoncée dans `DATABASE_URL`. La suite compare
ce nom à `current_database()` et exige le schéma `public`.
Les bases `p5_c0_app` et `p5_c0_t2` sont réservées aux essais du service.

### Reprise du calcul et de la lecture

Lors du premier passage par le service, les huit essais échouent
avant l’écriture des faits. Le chargement remplaçait les profils de
signaux du référentiel éditorial par ceux de la version de calcul.
Cette dernière ne possède pas ces lignes. Le chargeur doit conserver
la version de calcul pour les règles et la version éditoriale liée
pour les signaux.

Sur Windows, le premier essai de privation d’une source s’est terminé
avant le retrait du fichier. La projection était refusée, puis la
suppression des fichiers privés pendant le traitement de l’erreur
rencontrait un fichier encore ouvert. L’arrêt du processus par double
panique ne constitue pas un contrôle de disponibilité réussi.

L’essai Linux de V06 et V08 reprend les deux volumes de P3 et l’image
`rust:1.95-bookworm`. Les conteneurs éphémères
`astral-calcul-p3-p5-cN` utilisent le réseau de P5, le schéma
`public` de `p5_linux_cN`, les sources et éphémérides en lecture seule
et un espace temporaire de 128 Mio pour les copies privées.
Les archives, extractions et journaux locaux associés sont sous
`tmp_target/p3-p5-cN*`. Le numéro de correction remplace N.
Les bases Windows de validation sont nommées `p5_validation_cN`.

Le calcul candidat reçoit la portée du client technique et une sélection
d’école explicite. Le calcul et sa projection prennent successivement
le verrou de l’identité dans deux transactions. Une erreur de lecture
après la première validation laisse les faits terminés disponibles.
La reconstruction vérifie à nouveau les références, les sources et
les faits avant de restituer ou d’écrire une variante. Un changement
de langue conserve le calcul et possède sa propre lecture.

Le contrôle des maîtres utilise les références de la seule école choisie.
Sur B en maisons égales, le MC est en IX et sa maison symbolique reste
la X. Sur C et E, dans les deux écoles, l’effet de conjonction
`amplifying` est une intensité, avec une tonalité absente. La lecture
de ces effets conserve les mesures brutes et leur ordre.

Les dix tests de stockage et de service passent ensemble sous Windows
dans la recette ciblée. Le retrait d’une copie du fichier lunaire après
un premier succès est possible dans le même processus, sans modifier
la pile de test. L’appel suivant échoue. La version d’origine est aussi
écartée si le contenu de la copie change.

### Revue et contre-exemples

L’arbre initial `bbb9ae3` réussit les contrôles Windows du plan, V01
avec 57 tests de gouvernance, V02 avec une installation complète, V06
avec 26 tests, V08 avec 19 tests et le bloc 16 avec 468 tests.
Sous Linux, les 27 cas de V06 et les 19 de V08 passent.
Ces suites ne couvrent pas les quatre contre-exemples relevés par la
[revue du calcul](reviews/astral_calculator_refactor/REV-CALCUL-P5.md)
et la [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P5.md).

Sur `p5_c0_probe`, trois transactions distinctes et annulées remplacent
le moteur Placidus par le moteur de maisons égales, modifient la clé
du zodiaque tropical puis celle des coordonnées géocentriques.
À chaque essai, la liaison et le catalogue annoncent à tort que
les références sont disponibles.

Les bases `p5_c1_a` et `p5_c1_b` reprennent l’installation à vide,
`p5_c1_upgrade` et `p5_c1_hist` la migration et `p5_c1_bad` l’échec
injecté. Les copies `p5_fix_cN` sont réservées aux tests de correction.

La correction étend le contrôle à 45 tables. Sur `p5_c1_b`, chacune
des trois altérations invalide séparément la liaison et le catalogue.
Chaque annulation les rétablit. La double installation et les montées
conservent les 2 424 éléments de schéma comparés, les 226 clés étrangères
et l’historique des 49 tables. Le rejeu de 005 préserve les comptes et
la liaison sur les quatre bases. L’échec injecté laisse la base à 004
sans la colonne `fact_version`.

La copie `p5_geometry_c1` est réservée au bloc 7. Le constructeur de
la lecture délègue désormais la vérification des mesures au même contrôle
que l’enregistrement et la lecture liée. Le bloc 8 ajoute un moteur
de test qui retire un aspect du résultat Swiss, une altération du code
d’aspect sans perte de ligne et les trois mutations de systèmes. Le test
sur C et E compare aussi les faits au retour de la lecture liée.

### Résultats de la première correction

L’arbre `5fd0e1a0f37b1e92a591ce897f3d036da221e488` reçoit le verdict
indépendant CLEAN. Dans les deux écoles, C et E conservent leurs faits
bruts dans le même ordre tandis que le signal porte l’intensité
`amplifying`. Un aspect retiré au retour du moteur interdit le premier
commit. La modification isolée d’un code d’aspect reste lisible par le
dépôt, puis la validation applicative la refuse. Le défaut éditorial
après le premier commit permet toujours une reconstruction.

Pour rejouer, utiliser les [commandes du plan](cadrage/plan-corrections-calcul-astrologique.md)
dans une base dédiée avec les variables de recette de P1, P3 et P5.
Le bloc 1 vérifie le workspace et les 57 tests de gouvernance. Sous
Windows, le bloc 2 réussit, le bloc 6 compte 26 tests, le bloc 7 en
compte 72 et le bloc 8 en compte 21. Le bloc 16 compte 470 tests.
Sous Linux Bookworm x86_64, le bloc 6 en compte 27 et le bloc 8 en
compte 21. Aucun test ignoré dans ces exécutions. La qualification
intégrée et le retour sur copies relèvent de P10.

## Calcul astrologique · P4 · Aspects, secteurs et scores

Avancée — Les phases, les maîtrises et les secteurs concordent avec les témoins.
Blocage — Aucun sur P4. La revue indépendante valide le calcul candidat.
Décision — Vérifier les cohortes historiques séparément de la sélection des deux écoles.

V00 sur `main@d1cc005` confirme un arbre propre et les seules compositions
de recette déjà inventoriées. Dans `astral-calcul-p1-pg`, les bases `p4_a`
et `p4_b` sont vierges. `p4_upgrade`, `p4_bad` et `p4_baseline` reprennent
le socle 003 de `p2_c1_a`. La copie `p4_hist` de `p2_c1_hist` conserve les
32 calculs de P1. Les fichiers de recette de P4 sont dans `tmp_target/p4-*`.

Les 852 relations de cette copie comprennent 116 applications,
712 séparations et 24 exactitudes comptées sur les quatre systèmes.
Ces 24 relations ont un booléen d’application faux. La colonne est déjà
nullable en base, le contrôle d’énumération exclut l’état indéterminé.
Les profils publiés portent tous deux un seuil de phase de 0,1° et une
limite de station de 0,0001° par jour.

### Détection des phases

Sur `p4_baseline`, les huit thèmes Placidus calculés avec la CLI de
`d1cc005` reproduisent les 16 inversions parmi les 93 paires orientées
et 114 séparations injustifiées aux angles. Les six relations exactes
comprennent quatre paires entre corps et deux impliquant un angle.

La révision 004 a été appliquée avant consommation. Deux installations
et la montée de version depuis 003 donnent 159 tables, 1 883 lignes et
222 clés étrangères. Aucun écart de schéma ni de contenu hors horodatages
techniques. Les 49 tables historiques contrôlées restent identiques. Une
division par zéro injectée avant validation sur `p4_bad` préserve 003,
sans fonction ni libellé de la nouvelle version. `p4_val` et `p4_tests`
sont des copies de `p4_a`.

Avant le raccordement des opérations de T1, l’avis indépendant porte le
plafond de dix à douze fichiers de production. Les six fichiers de domaine,
calcul et signaux du plan s’accompagnent de deux données JSON, une migration,
du modèle de lecture, du contrôle de disponibilité et du port d’éphémérides
pour appliquer les seuils du profil aux mesures réelles. Les lectures,
écritures et conversions SQL transmettent déjà le champ sans branchement.
Les routes publiques restent en transition jusqu’à P8 et P9.

Un second avis indépendant autorise un treizième fichier avant son
édition. Dans `astrology/profile.rs`, rendre le code du contexte accessible
aux notes d’aspects évite de dupliquer ses trois valeurs.

### Témoins indépendants de variation

Les mesures du 24 décembre 2026 proviennent de l’[API Horizons du JPL](https://ssd-api.jpl.nasa.gov/doc/horizons.html)
version 1.2, mode OBSERVER, centre 500@399, UT, grandeur 31, précision
étendue, sortie CSV. Deux époques par paire sont séparées de 60 secondes.
Les cibles sont 301/799 pour B, 10/301 pour C et 299/999 pour G. Le modèle
est DE441 pour la Lune, le Soleil et Vénus, ura184_merged pour Uranus et
plu060_merged pour Pluton. Seules les dates de test et les cibles ont été
transmises. Les orbes ci-dessous sont calculés depuis les longitudes
écliptiques apparentes de date.

| Cas | Relation | Orbe initial | Orbe à +60 s |
|---|---|---:|---:|
| B | Lune carré Uranus | 1,4853820° | 1,4770688° |
| C | Soleil conjoint Lune | 0,2029738° | 0,1932423° |
| G | Vénus opposée à Pluton | 0,3639118° | 0,3633701° |

Les 93 phases orientées, quatre exactitudes entre corps, deux exactitudes
impliquant un angle et 114 autres relations aux angles concordent avec les
213 témoins. Pour les relations aux angles, les anciennes valeurs d’orbe
s’écartent au maximum de 0,002874062° des nouvelles après le changement
de temps de P3. La cohorte historique sert à comparer les phases. La mesure
absolue utilise les instants alignés de P3, puis la recette de P10.
Pour les deux écoles, le contrôle des nouvelles relations compare les
ensembles de clés, règles, limites, orbes et états. Il recalcule les positions
à ±60 secondes et à ±1 seconde pour lever une ambiguïté de variation.

### Secteurs et pondérations avant correction

Sur `p4_baseline`, les 32 thèmes de la révision P3 reproduisent les
18 écarts de maîtrise parmi les 96 maisons dominantes et 16 écarts de
secteur pour les 64 placements du MC et du FC. Les 92 dignités essentielles,
320 évaluations accidentelles, cinq phases lunaires distinctes et 320
mouvements (256 directs et 64 rétrogrades) servent de témoins de conservation.

La lecture de `p4_val` avec la révision 004 confirme quatre systèmes,
douze signes, quatre angles, six axes avec douze membres, trois modalités,
huit phases lunaires et sept affinités de secte. La base fournit quinze
définitions de conditions accidentelles, les paramètres de score accidentel
et deux profils de pondération Basic. La série classique de 38 règles est
distincte des douze domiciles de chacune des deux écoles contrôlés en P2.

Pour T2, un avis indépendant préalable porte le plafond de sept à huit.
Les quatre fichiers de calcul comprennent la déclaration du module
`astrology/rulership.rs`. Les règles natales de maîtrise et d’angles ainsi
que `build/mod.rs` et `build/rulership.rs` transmettent et utilisent l’école
et les cuspides du candidat. Le délégué `build/angles.rs` ne change pas.
Le raccordement des deux montages du service reste prévu en P5.

Le calcul et le montage de lecture ont été contrôlés sans écriture
de thème. La recherche indépendante de la cuspide précédente retrouve
les 64 placements du MC et du FC par école. Sur les 384 maisons de chaque
école, dont 96 repérées par les clés de la sélection historique, le signe
et le maître concordent avec les douze domiciles attendus. La IX de B
en Placidus débute en Sagittaire et relève de Jupiter. En maisons égales,
le MC de B se trouve en IX et garde son association symbolique à la X.
Le montage sans cuspides ne déduit plus un maître de maison d’un occupant.

### Explication des résultats

L’avis indépendant sur T3 autorise jusqu’à treize fichiers avant
élargissement. Outre les neuf producteurs, règles, validateurs et types
prévus et le module commun des maîtrises, trois points de passage sont
nécessaires. Le montage natal transmet le profil, le domaine réexporte
les types de contribution et la règle lunaire choisit son secteur avant
tout arrondi. Le délégué de construction ne décide pas du secteur.

Les deux profils de la base de recette portent huit facteurs de dominance,
huit poids de dignité essentielle, vingt-deux poids accidentels et leurs
paramètres. Le facteur d’angularité appartient au profil de dominance 2
avec un poids de 1,3. L’angle Soleil–Lune est classé sur huit intervalles
semi-ouverts. La nouvelle lune couvre notamment le passage de 337,5° à
22,5° par 0°.

Un second avis indépendant porte le plafond de T3 à quinze fichiers pour
la lecture du référentiel. Dans `domain/references.rs` et
`infra/db/runtime_queries/reference/profiles.rs`, l’identifiant du poids
est relié au code des seuls types essentiels référencés par les règles de
la version publiée. La lecture SQL de contrôle retrouve douze domiciles,
sept exaltations, douze exils et sept chutes. La protection de 003 couvre
ces types. Les quatre autres poids essentiels sans règle n’autorisent
aucune déduction de code. Les signes suivent l’ordre du référentiel.

Le relecteur a confirmé la portée de cette jointure et la substitution
de `rules/house_axes.rs` au délégué inchangé `build/lunar_phase.rs`.
Les règles d’axes portent le rendu localisé commun au producteur et au
validateur. Comparer un texte français à la seule formulation anglaise
rendait une lecture valide obsolète.

La vérification du montage de B avec ses signaux de placement a isolé
une seconde dépendance à la sélection. Après avis indépendant, la règle
`rules/angles.rs` remplace le délégué inchangé `validate/rulership.rs`
dans le périmètre de T3. Les quatre angles doivent être vérifiables même
si l’ascendant ne fait pas partie des signaux choisis. Un signal angulaire
présent reste soumis au contrôle de sa preuve.

Le parcours direct de P4 précède l’enrichissement des signaux par la
relecture SQL. Dans `p4_val`, les 14 profils de signal par objet, les
20 profils d’aspect et leurs 20 effets interprétatifs relèvent uniquement
de la version de référence 1. La version 2 du calcul ne fournit pas ces
valences à la sortie du calcul brut. Un signal d’aspect non enrichi échoue
au contrôle de lecture. En P5, le raccordement des montages doit fournir
les références éditoriales requises dès la première lecture et à la reprise,
sans choisir une version de secours ni supprimer un aspect du calcul.

Le profil classique 1 et le profil de lecture 5 diffèrent. Par exemple,
le poids d’expression du domicile vaut respectivement 0,7 et 1.
Les quinze conditions accidentelles ont leurs propres variations de score.
Leurs codes ne recouvrent pas ceux des vingt-deux poids accidentels.

Le calcul géométrique regroupe les termes par secteur réel et par objet.
Chaque terme expose ses références, sa valeur, son poids et leur produit.
La somme des produits donne le score du secteur avant sélection de lecture.
La maîtrise de la première cuspide, l’angularité et la nature luminaire
sont des indicateurs. Une maison angulaire ou la proximité d’un angle
suffit pour l’angularité. Le cumul de ces deux critères n’ajoute pas de
seconde contribution. La part de maisons gouvernées et la part
des autres points reliés par aspect se calculent sur les ensembles complets.
Pour les corps, la condition accidentelle rapporte le résultat borné à son
intervalle. La hauteur détermine le côté de l’horizon et la hauteur maximale.
Une égalité au maximum conserve tous les ex æquo.

Le montage candidat normalise les sommes des secteurs avant de classer
les axes. L’ancien montage conserve ses critères éditoriaux, avec un seul
passage par la voie des angles pour un point angulaire. Le constructeur
candidat restitue ensemble la projection et les faits indépendants de sa
sélection. À la réutilisation en P5, le
contrôle des sources des maîtres reçoit les références de la seule école
retenue, comme au premier montage.

Les dix corps portent chacun une évaluation des dignités. Pour les trois
corps hors de la série classique, le calcul indique que celle-ci ne
s’applique pas. Sur les 32 thèmes par école, les tests retrouvent les
92 dignités essentielles et les 320 évaluations accidentelles. Ils
exercent aussi chaque règle de la série classique et les deux côtés
des huit frontières lunaires. Les chaînes de maîtres s’arrêtent au
premier retour sur un corps déjà rencontré. Une boucle de sept corps
permet de détecter le retour de l’ancienne coupure à six.

### Témoins de mouvement et d’horizon

Une seconde intégration de Swiss via Python utilise les copies de recette
à Paris, à 2,3522° est, 48,8566° nord et 0 m. Pour Mercure, `utc_to_jd`
puis `calc_ut` avec les indicateurs Swiss et vitesse donnent le 1er avril
2024, à 21 h 14 min 30 s, 22 h 14 min 30 s et 23 h 14 min 30 s UTC,
respectivement +0,00492779079, −0,00000014769 et −0,00492126245 °/jour.

Pour le Soleil, la position équatoriale topocentrique et la hauteur
géométrique sans réfraction fournie par `azalt` encadrent les changements
de secte le 1er janvier 2000 en UTC. Les hauteurs passent de −0,001617927°
à +0,000585378° entre 07 h 50 min 21 s et la seconde suivante, puis de
+0,000969311° à −0,001233898° entre 15 h 57 min 32 s et la seconde suivante.
Ce contrôle vérifie l’intégration du moteur sans prétendre mesurer une
visibilité optique.

### Reproduction et revue

Appliquer les [blocs 1, 2 et 7 du plan](cadrage/plan-corrections-calcul-astrologique.md)
puis la commande du bloc 16 sur la base de recette 004 en utilisant
le conteneur et le port explicites de P1. La suite `calculation_geometry_tests`
lit les données de `tests/fixtures/calculation/` et les deux profils publiés.
La base `p4_validation_c0` est une copie sans calcul de `p4_a`.
Un premier passage du bloc 16 a révélé que le catalogue de test s’arrêtait à
trois phases. Avec le quatrième libellé et la comparaison stricte conservée,
les six tests de `projection_label_catalog_tests` passent.
Le [rapport de revue](reviews/astral_calculator_refactor/REV-CALCUL-P4.md)
et le [contrôle des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P4.md)
distinguent les preuves du calcul candidat du raccordement des routes.

### Contrôle des conditions à la publication

Sur `p4_validation_c1`, copie de la première 004, quatre transactions
annulées ont pu changer le delta de la maison angulaire de 0,25 à 0,2,
désactiver l’affinité du Soleil, retirer le déclencheur de proximité du MC
et vider les affinités. Après annulation, on retrouve 0,25, sept affinités
et quinze déclencheurs. Sur les copies `p4_c1_*` du premier correctif,
PostgreSQL refuse ces quatre opérations après publication.

Le contrôle de la montée depuis 003 injecte aussi chaque anomalie avant
la migration dans une transaction annulée. La suppression d’un déclencheur
et les désactivations des références sont détectées. La première garde
accepte encore un delta modifié en amont. Les copies `p4_c1r_*` servent
à vérifier la correspondance des valeurs avec le catalogue d’origine.

La garde complétée dans 004 refuse les quatre altérations en amont et
les quatre mutations après publication. Les deux installations vierges
et la montée de version concordent de nouveau sur les 159 tables, les
1 883 lignes et les 222 clés étrangères. Les 49 tables historiques
contrôlées restent identiques. La panne injectée laisse la révision 003
intacte. La copie `p4_check_c1` de `p4_c1r_a` est réservée à la validation.

Au second passage, le profil chargé fournit les définitions, déclencheurs
et affinités de l’école publiée. Le montage compare les valeurs et
reconstitue les index. Il refuse aussi bien la perte simultanée d’une
définition et de son déclencheur qu’un changement de delta. Il contrôle
la sélection natale complète sur les positions et le profil, y compris
pour distinguer une sélection vide d’une liste effacée.

La validation indépendante sous Windows de l’arbre `d48705e`, sur la
copie `p4_check_c2` du même modèle, réussit V01, V02, V05 et V07,
les six tests de projection et les 458 tests du bloc 16 sans saut.
La qualification intégrée des clients et des deux plateformes reste
prévue dans les lots suivants.

## Calcul astrologique · P3 · Mesures communes

Avancée — Les calculs complets et simplifiés concordent à la frontière de 0°.
Blocage — Aucun sur P3. La revue indépendante a rendu CLEAN.
Décision — Vérifier la source native sur les deux plateformes.

V00 sur `main@b7cbf36` ne montre que les changements attendus et les
compositions de recette de P1. Les bases `p3_val` et `p3_linux` dans
`astral-calcul-p1-pg` reprennent `p2_c1_a`. Les fichiers temporaires
sont réservés à `tmp_target/p3-*`. Les essais Linux utilisent le réseau
`astral-calcul-p1-net`, l’image dédiée `rust:1.95-bookworm`, les volumes
`astral-calcul-p3-cargo` et `astral-calcul-p3-target` et des conteneurs
éphémères `astral-calcul-p3-*`, sans port publié. La copie des éphémérides
est distincte du dossier source.

Avant T1, l’avis indépendant sur `b7cbf36` approuve sept fichiers au lieu de
cinq. Les deux raccordements supplémentaires concernent les entrées candidates
de P2, dans `application/chart_context.rs` pour les deux parcours natals et
`features/horoscope/contracts.rs` pour l’horoscope qui contourne les constructeurs.

### Témoins de départ de P3

La copie `p3_control` issue de `p2_c1_a` est réservée à la CLI Linux de
`b7cbf36`. L’extraction Git `tmp_target/p3-base` sous Bookworm donne 13 tests
simplifiés et un test Swiss réussis. La CLI accepte pourtant la latitude
91° en signes entiers, la longitude 362,3522° en Placidus, et le 1er janvier
1750 à midi UTC. À Tromsø en Placidus, le diagnostic se limite à un échec
des maisons. À Paris le 20 mars 2024 à 03 h 06 min 24 s UTC, la table
`astral_calculated_chart_object_positions` contient 360° pour le Soleil,
avec le premier signe du zodiaque.

La liaison Python Swiss 2.10.03 avec les copies locales et `utc_to_jd`
donne, pour le Soleil géocentrique apparent, 359,999986925759° à la
seconde 23, 359,999998424399° à la seconde 24 et 0,000009923040° à la
seconde 25. Pour B en Placidus, JD TT 2451545,0007428704 et JD UT1
2451545,00000411 donnent un ASC à 26,776557491259° et un MC à
281,784605814713°. Ce témoin vérifie le branchement et la précision
de calcul avec le même moteur. La comparaison externe relève de P10.

Après calcul de B, trois processus neufs relisent l’identifiant 6 malgré
le retrait séparé de `semo_18.se1`, `sepl_18.se1` et `seas_24.se1`.
Seul le troisième succès est attendu. Chaque essai utilise une copie
privée éphémère dans le conteneur de contrôle.

Avant T2, l’avis indépendant sur `b7cbf36` approuve sept fichiers au lieu
de six. `features/natal/application/natal_calculation_service.rs` doit
interroger le port sur l’instant et les corps demandés avant que la politique
de réutilisation puisse restituer ou reconstruire un résultat. La persistance
et l’identité complète restent du ressort de P5.

Avant T3, l’avis indépendant sur `b7cbf36` approuve sept fichiers au lieu
de six. `features/simplified/facts.rs` appelle le calcul julien et le
classement parallèles pour l’instant déclaré et les instants échantillonnés.
Les deux branches devront consommer le même port de calcul.

### Contrôle local des écarts

Avec la même copie des fichiers et les mêmes entrées, la liaison Python
calcule les dix positions par `calc_ut` en mode Swiss avec vitesse.
La hauteur géométrique est la deuxième composante de `azalt` sur les
coordonnées équatoriales topocentriques, à altitude nulle. `houses_ex`
donne les cuspides, l’ascendant et le milieu du ciel. Les deux autres
angles leur sont opposés. Les écarts sont circulaires pour les longitudes,
les angles et les cuspides. Le tableau donne les maxima en secondes d’arc,
et en secondes d’arc par jour pour la vitesse.

| Version et instant | Longitude | Latitude | Vitesse | Hauteur | Angle | Cuspide |
|---|---:|---:|---:|---:|---:|---:|
| Départ, B | 0,13178 | 0,17634 | 0,16945 | 3,35764 | 10,28697 | 10,28697 |
| Départ, 20 mars à 03 h 06 min 24 s | 0,18694 | 0,16972 | 0,16735 | 1,16467 | 1,80427 | 2,53728 |

### Résolution civile et géographique

Sur la base de P2, deux des trois premiers témoins échouaient, pour le
repère sidéral et la date inexistante. Le résolveur partagé utilise maintenant
`chrono-tz 0.10.4`, données IANA 2025b. La résolution historique dépend des
transitions disponibles dans cette édition et ne constitue pas une attestation
de l’heure effectivement observée par une personne.

Sur l’arbre intermédiaire `0163d3e2`, les huit nouveaux tests passent sur
Windows et Linux, dont les deux décalages de l’automne à Paris, les journées
de 23 et 25 heures, la date sautée à Apia, Katmandou sans coordonnées et
les trois entrées candidates. V01 et V05 réussissent sous Windows.
L’ancien test natif en mode Moshier ne vaut pas preuve de la source.
La recherche exhaustive des secondes admissibles est prévue en P6.

La mesure Clippy de T1 compare la base et la copie Git du candidat avec
`cognitive-complexity-threshold = 0` dans `tmp_target/p3-t1-clippy` et deux
cibles distinctes. Aucun score mesuré n’atteint 16 dans les sept fichiers
de production concernés. Le résolveur de l’instant civil passe de 5 à 1,
la préparation de l’horoscope de 2 à 5. Les corps ignorés par le lint ne
font pas partie de cette comparaison.

Les contrôles de la CLI réservent les suffixes `_win` et `_deb` aux copies
Windows et Linux de `p2_c1_a`. La première série est `p3_t2`. Les copies
`tmp_target/p3-without-*` contiennent les cinq fichiers conservés pour
chacun des retraits AC07.

Avec la liaison Python 2.10.03, après fermeture et réouverture du jeu
complet pour chaque date, la demande Swiss avec vitesse renvoie à minuit
UTC le 1er janvier 1800 le masque 260 pour le Soleil et 258 pour la Lune.
Le 1er janvier 2400 à minuit, les deux masques sont 258 et les fichiers
effectifs sont encore ceux de la série 18. Le 31 décembre 2999 à
23 h 59 min 59 s, les deux masques sont 260. La première valeur, 260,
indique un repli vers Moshier qui impose le refus. Ces observations
illustrent les limites d’une estimation de couverture par année seule.

### Source native

Sur l’arbre intermédiaire `1eb8c096`, V06 réussit sous Windows et
Bookworm avec dix tests de calcul, treize du simplifié et une sonde
Swiss. Le test de repli demande Swiss dans un dossier ne contenant que
`seas_24.se1`. Le moteur renvoie 260 et l’adaptateur le refuse.
Les trois retraits séparés s’exécutent dans des processus neufs,
après remplissage du cache. Les deux fichiers requis sont nommés dans
les refus. Le troisième retrait conserve le même résultat.

La [conversion Swiss](https://www.astro.com/swisseph/swephprg.htm)
donne les jours juliens TT et UT1. Les appels UT utilisent le second.
Avant 1972, la conversion assimile le temps civil fourni à UT1. La
valeur de ΔT dépend du modèle Swiss et ne constitue pas une mesure
de rotation terrestre. G et B contrôlent les deux conventions.
Le verrou couvre la configuration, les appels natifs et la copie des
données des fichiers utilisés. Le calcul géocentrique et celui de la
hauteur topocentrique géométrique sont distincts.

La copie `p3_http` issue de `p2_c1_a` est réservée au routeur de recette.
Les sorties correspondantes restent sous `tmp_target/p3-http-*`.

Le complément HTTP de T2 sur `00140a52` vérifie le routeur réel en
mémoire, avec le dépôt PostgreSQL et les fichiers Swiss. Le test ciblé
`http_ephemeris_sources::http_source_replay` réussit en 8,66 s sous Windows
et 6,79 s sous Bookworm. Pour Tromsø, Placidus donne 422 avec le code
`INVALID_HOUSE_GEOMETRY`, les signes entiers donnent 200. Pour 1750,
le serveur renvoie 422 avec `EPHEMERIS_OUT_OF_RANGE`. Les retraits de
la Lune et des planètes donnent chacun 503. Le seul retrait de
`seas_24.se1` conserve le succès et l’identifiant de B.

### Positions avant classement

Le calcul simplifié utilise le même port que le calcul complet. Avec un
lieu et une heure précise, les signes sont dérivés des positions du thème.
Sans géométrie locale, la mesure géocentrique est groupée par instant.
Les longitudes, vitesses, hauteurs et cuspides ne sont plus arrondies
avant les décisions. La sélection exhaustive des instants relève de P6.

Les bases `p3_t3_win` et `p3_t3_deb` reprennent le socle 003. Sur la CLI
Windows intermédiaire `656a69d1`, la relecture SQL des cinq témoins B, G
et 23, 24, 25 secondes après 03 h 06 UTC le 20 mars 2024 donne partout un
écart inférieur à 0,000000002″ pour les coordonnées, angles et cuspides
et à 0,000000002″ par jour pour la vitesse. Les chiffres de la longitude
solaire de B, 280,36892288835134° en mémoire et 280,368922888351° en base,
illustrent la différence entre tolérance numérique et conservation exacte.
La migration des faits de P5 devra garantir cette seconde propriété.

### Contrôles de la première proposition

Sur `9b12fd66`, la CLI sous Windows utilise `p3_c0_win` et celle de
Bookworm `p3_t3_deb`. Les écarts maximaux des cinq témoins restent
inférieurs à 0,000000002″ pour les coordonnées, hauteurs, angles et
cuspides et à 0,00000014″ par jour pour les vitesses. La première
[revue indépendante](reviews/astral_calculator_refactor/REV-CALCUL-P3.md)
relève quatre points malgré les contrôles réussis. Les
[frontières du lot](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P3.md)
restent inchangées. Les séries suivantes `p3_cN_win` et `p3_cN_deb`
réservent des copies distinctes du même socle par correction N.

### Résultat de P3

L’arbre `4ab7174744c09fd4f8f855c3328f5e73df8452f8` a reçu le verdict
indépendant CLEAN après trois corrections. Les séries de recette ont utilisé
les suffixes `c1`, `c2` et `c3`. Rejouer les blocs 1, 6 et 16 de la
[matrice](cadrage/plan-corrections-calcul-astrologique.md#7-verification-matrix)
sous Windows sur le socle 003, puis le bloc 6 sous Bookworm avec sa copie
des fichiers et le test HTTP ciblé décrit plus haut.

V01 donne 57 tests de gouvernance réussis. V06 donne 26 tests sous Windows
et 27 sous Bookworm avec la vérification Unix supplémentaire du lien
symbolique. Le bloc 16 donne 437 tests réussis sous Windows sans saut,
dont 28 HTTP. Le test ciblé du routeur réussit aussi sous Bookworm.

Sur B, G et les trois secondes du passage de mars, les deux plateformes
respectent les maxima constatés sur la première proposition. À la seconde 24
le Soleil reste en Poissons et à la seconde 25 il entre en Bélier.
La qualification G2 de P3 porte sur les témoins locaux alignés.
La comparaison indépendante étendue reste prévue en P10.

## Calcul astrologique · P2 · Écoles et règles

Avancée — Les deux écoles sont isolées sur la révision 003.
Blocage — Aucun sur P2. La revue indépendante a rendu CLEAN.
Décision — Vérifier les opérations candidates avant de les raccorder aux mesures astronomiques.

### Point de départ et recette

Base `main@1e2352f`, arbre propre. V00 constate les seules compositions de
recette de P1. Aucune instance Astral de développement à mettre à jour.
La base de référence contient un seul brouillon non verrouillé, quatre systèmes,
12 domiciles primaires traditionnels et trois modernes. Chacune des deux écoles
compte 39 règles d’orbe actives dont cinq de progression hors périmètre,
19 natales, dix de transit et cinq de ciel à ciel. Les 38 règles de dignité
essentielle constituent une série distincte.

Le [conteneur isolé de P1](#suivi-de-recette) héberge les bases de P2.
`p2_vierge` et `p2_bis` sont initialement vides. `p2_upgrade` et `p2_panne`
sont des copies de `p1_vierge` en 002 avec 157 tables publiques et 32 calculs.
`p2_socle` a été installée directement en 002 sans calcul, avant les changements.
`p2_histoire` reprend les 197 tables de `p1_c1_hist`, également en 002.
Les sorties de contrôle de P2 sont réservées à `tmp_target/p2-*`.
Le répertoire `tmp_target/p2-002` contient les sources d’installation
extraites du commit `1e2352f`. Les séries `p2_t1_*` puis `p2_pub_*` utilisent
chacune les suffixes `a` et `b` pour les bases vierges, `old` pour le socle
002 de ce commit et `bad` pour le même socle avec une règle modifiée.
`p2_pub_hist` est une nouvelle copie de `p1_c1_hist`. `p2_pub_val` est la
copie de validation de `p2_pub_a`. `p2_validation` a servi
au contrôle HTTP intermédiaire. Les anciennes copies `p2_upgrade` et
`p2_panne` précèdent la première correction de P1. L’absence de la colonne
`updated_at` des services a fait refuser la première, malgré son marqueur 002.
Ces copies ne participent pas aux mesures de conformité.
La série `p2_v05_*` reprend les suffixes `a`, `b`, `old`, `bad`, `hist` et
`val` après ajout de la borne de durée aux deux profils.
La série `p2_c1_*` reprend ces suffixes pour la première correction.
La base `p2_c2_val` est une nouvelle copie de `p2_c1_a`. La sonde de
conversion avant correction est `tmp_target/p2-float-transport.exe` avec
ses symboles dans `tmp_target/p2-float-transport.pdb`.

### Publication 003

Sur la série `p2_v05`, les deux installations et la montée de version
depuis 002 donnent chacune 159 tables publiques, 1 882 lignes et 222 clés
étrangères. La comparaison porte sur les colonnes, contraintes et index
ainsi que sur toutes les lignes, hors horodatages techniques des profils
éditoriaux et des services. Aucune différence. Sur la copie avec historique,
les 49 tables contrôlées restent identiques, dont les 32 calculs, 852 aspects,
448 positions et 384 cuspides. La migration refuse un orbe de 77° substitué
aux 10° du brouillon original, conserve le marqueur 002 et ne laisse
aucune table de profil de calcul partiellement installée.

La révision verrouillée `calculation_2026_v1` donne 12 maîtrises par école,
35 règles actives sur les cinq majeurs par école et 38 règles essentielles
communes, indépendantes des maîtrises modernes. Sur une copie de travail de
la publication, le contrôleur refuse le Soleil classé comme angle, l’Ascendant
comme maître du Bélier et la suppression d’une condition accidentelle.

### Choix de la règle

Le dépôt charge l’école et la version demandées en une requête. Le calcul pur
ordonne les règles par contexte, priorité, nombre d’identifiants explicites,
puis nombre de classes précises. Une égalité entre règles distinctes échoue.
La décision contient les règles candidates, le sens et le rang, le seuil et
l’identifiant de la règle retenue ou celui de la définition natale utilisée.

Dans une base éphémère, la [fixture](../tests/calculation_profile_fixture.rs)
publie une seconde révision avec un orbe moderne de 7° pour la conjonction
Soleil–Mercure. La séparation de 8,4796° de B est retenue en traditionnel
à 10° et refusée en moderne à 7°. La révision moderne d’origine reste à 10°.
Le sextile ordinaire inclut exactement 4° et exclut le flottant suivant.

### Entrées candidates

L’entrée commune sépare l’école, la révision des règles, le profil prédictif
et le profil éditorial. Le natal complet demande un lieu. Le simplifié peut
conserver une précision limitée. Une heure exacte, une journée sans heure
et une fenêtre approximative sont distinctes. La durée maximale d’une fenêtre
explicite vient du profil, soit 180 000 secondes pour les deux écoles.
La construction exhaustive de l’ensemble des instants relève de P6.

L’horoscope compare sa sélection à l’identité obtenue par un port de lecture.
Le test fournit un adaptateur de recette. Le champ historique
`calculation_profile_id` désigne un profil prédictif et ne prouve aucune
école. La persistance des nouvelles identités relève de P5.

Rejouer les blocs 1, 2 et 5 de la [matrice](cadrage/plan-corrections-calcul-astrologique.md#7-verification-matrix)
avec les variables de recette de P1 et une base 003. Le témoin à deux versions
s’exécute dans le bloc 2 sur une base éphémère. Le bloc 5 lit le catalogue et
exerce les entrées candidates. Voir la [revue générale](reviews/astral_calculator_refactor/REV-CALCUL-P2.md)
et la [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P2.md).

### Première correction de P2

La revue de `7b3c2b46` a mis en évidence une différence entre les types
admis par PostgreSQL et ceux que le calculateur peut lire. Le contrôle
avant publication vérifie désormais les entiers, les nombres finis, les
bornes, les champs obligatoires et les valeurs facultatives.

Sur `p2_c1`, la comparaison des schémas, des données et de l’historique
reproduit les résultats de la série précédente. Les essais transactionnels
rejettent les quinze variantes invalides, dont l’identifiant fractionnaire,
le poids de maîtrise absent, les nombres non finis et deux seuils distincts
devenant égaux en double précision. Le brouillon témoin valide, une borne
facultative nulle et une limite différente restent publiables.

### Deuxième correction de P2

Sur `948c2d64`, les 424 tests Windows ont réussi en 75,49 s. La relecture
a révélé deux seuils voisins que le décodeur JSON confondait. PostgreSQL
distingue `0.65999999999999808` et `0.65999999999999809`. Le premier
produit la représentation binaire `3fe51eb851eb850d`, le second
`3fe51eb851eb850e`. La lecture JSON initiale donnait deux fois la première.
Le test de publication utilise désormais ces deux valeurs pour contrôler
la lecture par le dépôt avec le décodage `float_roundtrip` de `serde_json`.

Sur l’arbre `3b4368cc8d902e92e7aca956272a3a705dc1c595`, V01 réussit
avec 57 tests de gouvernance, V02 avec le témoin de publication et V05
avec douze tests. Le bloc 16 sous Windows réussit avec 424 tests en 101,97 s.
La qualification multiplateforme complète reste prévue en P10.
Le relecteur n’a pas pu comparer les scores Clippy avant et après.

### Frontières

Avant le développement du chargeur, le relecteur a approuvé le passage de
sept à neuf fichiers de production pour P2-T2. Le module privé des références
exige un réexport explicite par `domain/mod.rs`. Le dépôt
`infra/db/reference_repository.rs` possède l’accès privé aux requêtes SQL
et peut ainsi implémenter le port sans exposer l’infrastructure au domaine.

## Calcul astrologique · P1 · Restitution natale

Avancée — Les 32 demandes de la matrice aboutissent au premier appel et à la relecture.
Blocage — Aucun pour P1. La conservation intégrale des faits relève de P5.
Décision — P1 est clos après la quatrième revue de correction.

### Suivi de recette

Base Git `main@e87f97a`, sans instance Astral de développement détectée par Compose.
Projet local hors Compose `astral-calcul-p1`, réseau `astral-calcul-p1-net`,
conteneur `astral-calcul-p1-pg`, label `astral.recette=calcul-p1` sur les deux.
Image de recette `postgres:18-bookworm` (18.7), port `127.0.0.1:56194` vers
5432, stockage en mémoire `/var/lib/postgresql` de 3 Gio, aucun volume persistant.
La base `historique` reproduit le protocole de l’audit, `recette` sert aux suites du
candidat. Les bases `amorce`, `amorce_b`, `migration`, `reprise`, `incomplete`
et `rollback_test` sont réservées aux essais d’installation et de reprise.
La base `p1_copie` reproduit les 32 calculs de `historique` pour la montée de version.
`p1_vierge` a été initialisée en 001 puis migrée en 002. `p1_relecture` a été
initialisée directement en 002. Le test d’installation crée ses bases éphémères
`p1_test_<processus>_<instant>_<cas>` dans le même conteneur, puis les retire.
Les bases `p1_cli`, `p1_api`, `p1_cli_b`, `p1_api_b` et `p1_validation` séparent la parité sur B des
contrôles croisés. Les sorties de comparaison locales et les sondes associées
restent sous `tmp_target/` avec le préfixe `p1-`.
Le projet Compose temporaire `astral-calcul-p1-wrapper` utilise
`tmp_target/p1-compose.yaml`, le réseau `astral-calcul-p1-wrapper_default`,
le même type d’image et le port `127.0.0.1:56196` pour la base `wrapper`.
Les cinq conteneurs portent le nom du projet suivi de `-postgres-1`,
`-astral_gateway-1`, `-astral_llm_api-1`, `-astral_llm_worker-1` et
`-astral_calculator_http-1`. Stockage en mémoire uniquement. Les quatre
derniers exécutent une attente pour observer les arrêts demandés par le script.
Ce contrôle porte uniquement sur l’ordre de démarrage et le refus d’admission.
Pour la première correction, les bases dédiées `p1_c1_hist`, `p1_c1_val`
et `p1_c1_panne` reprennent respectivement l’historique, la validation et la
panne provoquée. La seconde base `autre` du conteneur `wrapper` sert de témoin
pour les erreurs de cible. Le projet `astral-calcul-p1-ops`, sous
`tmp_target/p1-ops/`, ajoute le réseau `astral-calcul-p1-ops_default` et six
conteneurs aux mêmes suffixes que le projet précédent, plus `-mercure-1`.
La base `cible` y fonctionne sans port publié. La recette utilise la même image,
un stockage en mémoire et une copie des scripts, configurations, seeds et SQL.
Les réponses HTTP de ce test de routage sont simulées sur une adresse de boucle
locale. Une commande `psql.cmd` témoin relie le processus hôte au vrai client
PostgreSQL de la base secondaire et compte ses invocations.
La base vide `astral` de ce projet détecte les écritures sur la cible par défaut.
Le projet parallèle `astral-calcul-p1-published` sous `tmp_target/p1-published/`
utilise les mêmes six suffixes, le réseau `astral-calcul-p1-published_default`,
le même stockage en mémoire et la publication `127.0.0.1:56197` par le fichier
`docker-compose.dev-db-port.yml`. Sa table témoin `p1_sentinel` sert à contrôler
la conservation de la base `cible`.
Le projet `astral-calcul-p1-transport` sous `tmp_target/p1-transport/`
reprend cette composition sur `127.0.0.1:56199`, avec son propre réseau
`astral-calcul-p1-transport_default`, les six mêmes suffixes et deux bases
en mémoire, `cible` et `astral`. Les variables du client PostgreSQL indiquent
volontairement un port erroné. Une sonde de connexion locale (`cargo.cmd`
et `route.py`) contrôle la destination transmise aux sous-processus de test.
Elle est réservée à cette copie isolée. Les vérifications Rust sont exécutées
séparément avec le vrai Cargo.
Le projet `astral-calcul-p1-health`, dossier `tmp_target/p1-health/`,
réseau `astral-calcul-p1-health-net` et conteneur `astral-calcul-p1-health-postgres-1`,
utilise l’image du projet `postgres:18-alpine` sur une base `cible` vierge.
La surcharge change uniquement les noms, l’étiquette de recette, le redémarrage
et le stockage en mémoire de 512 Mio. Aucun port publié ni volume persistant.
Répertoires et fichiers temporaires dédiés dans `tmp_target/` pour Cargo
(`cargo-home`, `debug`, `tmp`), compilation `build-p1.log`, sonde `p1-router.exe`
et symboles, sonde de relecture `p1-002-router.exe`, ses symboles, diagnostic
de types et journaux `p1-*.log`. Les six fichiers Swiss existants de
`ephe/se-2026a` sont conservés.

La sonde a utilisé `build_app` et le routeur réel en mémoire, avec les entrées de
[`natal_matrix.json`](../tests/fixtures/calculation/natal_matrix.json).
Le schéma historique a reçu les cinq profils, puis 155 tables, 1 599 lignes et
218 clés étrangères, sans omission. Sur 32 calculs, 24 réponses HTTP 200 et
8 erreurs `REFERENCE_DATA_MISSING` pour C et E avant correction.

### Témoins de régression

Sur les huit thèmes Placidus, les [aspects](../tests/fixtures/calculation/historical_aspect_cohort.json)
comptent 93 paires de corps orientables, quatre exactes, 114 aspects aux angles
sans vitesse hors seuil et deux aux angles dans le seuil. La comparaison de la
vitesse relative et de l’orbe à ±60 s donne 45 aspects appliquants et 48 séparants.
Les 16 inversions d’origine sont reproduites. La mesure utilise Swiss 2.10.03
par une autre interface et ne constitue pas une référence astronomique indépendante.
Les [96 maisons dominantes](../tests/fixtures/calculation/historical_house_cohort.json)
sont identifiées par cas, domification et numéro. Leur signe dérivé de la cuspide
diffère 18 fois de la sélection historique. Ces cohortes restent distinctes des
ensembles que sélectionneront les nouveaux profils.

Les requêtes [aspects](../tests/fixtures/calculation/historical_aspects.sql) et
[maisons](../tests/fixtures/calculation/historical_houses.sql) s’appliquent à une
copie contenant uniquement les 32 cas. Les identifiants techniques ne font pas
partie des clés de comparaison.

### Installation et projection

L’importeur vérifie la cible et la révision. Sur base vide, il installe les cinq
profils avant les tables qui les référencent. Sur une base connue, il applique les
deltas dans une transaction sous verrou. Le [guide Docker](GUIDE_DEBUTANT_DOCKER.md)
décrit l’adoption explicite d’une base sans marqueur et le démarrage des lecteurs.
Le SQL reste dans l’infrastructure. Les valeurs de rendu sont issues du catalogue.
La projection conserve le modificateur d’intensité dans son propre champ optionnel.
Quand la tonalité manque, elle résout le texte associé à la langue demandée.

En 002, les deux parcours donnent 155 tables de référence identiques ligne à ligne,
1 606 lignes, 218 clés étrangères et cinq profils, hors table de révision.
Les cinq textes d’absence de tonalité et deux modificateurs expliquent les sept
ajouts. Sur la copie migrée, la comparaison avant relecture a confirmé la conservation
intégrale de 32 calculs, 852 aspects, 448 positions, 384 cuspides, 32 charges utiles
et 1 430 signaux. Les 32 demandes ont retrouvé les mêmes identifiants en HTTP 200.
Sur base neuve, 32 premières réponses et 32 relectures ont également réussi.

Le test de l’exécuteur PowerShell a initialisé puis vérifié la révision 002.
Après désactivation du profil `natal_basic`, les quatre lecteurs de test sont
restés arrêtés et PostgreSQL a conservé l’état antérieur à la tentative.

La comparaison des 32 premières réponses avec leur relecture a confirmé
l’égalité de `llm_payload.dynamics`. Une différence plus large reste à traiter en
P5. Sur B, la mention `Angular house` disparaît de
`llm_payload.core_identity.moon.conditions`. Deux relectures consécutives ont
ensuite produit les mêmes réponses. Le succès de la projection ne valide donc
pas encore la conservation de tous les faits.

### Repères et contrôles P1

La requête de repères utilise `frame_family` et ne propose que les cadres
d’observation à la CLI. Le choix du système passe par la correspondance entre
code et identifiant. Le cas B de V04 sur deux bases initialement vides donne
deux JSON strictement égaux en CLI et HTTP, puis deux relectures strictement
égales. Un code inexistant, une grille écliptique, deux cadres non pris en charge,
un couple contradictoire et deux identifiants invalides ont tous produit le code
de sortie 1.

Rejouer les blocs 1 à 4 et 16 de la [matrice de vérification](cadrage/plan-corrections-calcul-astrologique.md#7-verification-matrix)
avec `DATABASE_URL` réservé à la recette et `ASTRAL_EPHEMERIS_PATH` absolu.
Pour V02 et V16, définir `ASTRAL_CALCULATION_BOOTSTRAP_CONTAINER` et
`ASTRAL_CALCULATION_BOOTSTRAP_PORT` à partir du conteneur et du port publiés
ci-dessus. Pour les contrôles HTTP locaux sans authentification, définir
`ASTRAL_CALCULATOR_API_KEY` à la chaîne vide dans le processus de test.

Voir la [revue générale](reviews/astral_calculator_refactor/REV-CALCUL-P1.md)
et la [revue des frontières](reviews/astral_calculator_refactor_feature_boundaries/REV-CALCUL-P1.md).

### Première correction de P1

Sur l’arbre initial `c3e1d50d`, la validation Windows avait donné 416 tests
réussis en 54,59 s. La revue a identifié quatre scénarios supplémentaires.

- **P1-R01** — Désactiver `dynamic_quality/intensification` a fait échouer
  `--verify-only` et produit HTTP 503 sur `/health/ready`. Après restauration,
  la vérification SQL, la disponibilité et le calcul C ont réussi.
- **P1-R02** — Avec une URL dirigée vers `autre`, le bootstrap et la mise à jour
  ont refusé la cible. Avec `postgres:5432/cible`, les deux ont exécuté les
  synchronisations SQL dans le conteneur sélectionné. Aucun appel supplémentaire
  au client hôte après sa sonde de contrôle, et zéro table dans `autre`.
- **P1-R03** — Avec un job synthétique dans la vraie table `llm_jobs`, la
  passerelle et l’API de soumission ont été arrêtées, le worker et le calculateur
  conservés en fonctionnement. La base est restée en 001 pendant le traitement.
  Après simulation de sa fin en base, le script a arrêté les lecteurs restants
  et migré en 002. Les huit scripts SQL du démarrage LLM passent sur une base
  neuve et une copie historique. Les 16 services sont conservés et la clé
  étrangère des jobs pointe vers `service_code`.
- **P1-R04** — Les tests comparent les conjonctions de C et E à une vraie
  tonalité et vérifient explicitement le témoin sans conjonction.

### Deuxième correction de P1

Sur `07c6cc3f`, 416 tests ont réussi en 34,73 s. La première relecture a
clos R01, R03 et R04. R02 restait ouvert pour les bascules de fournisseur
et R05 concernait la perte possible du port PostgreSQL au démarrage.

- **P1-R02** — Avec le client hôte témoin puis sans client hôte, les deux
  fournisseurs de `cible` passent en mode simulé. Après restauration, les
  modèles et les cinq profils correspondent exactement aux valeurs initiales.
  La base `astral` reste vide et le compteur de la commande hôte reste à une
  invocation de contrôle. L’URL contenant `CIBLE` est rejetée.
- **P1-R05** — Sur le projet avec publication, le démarrage conserve le même
  conteneur PostgreSQL, son port 56197 et la valeur témoin 617.
  Sur le second projet, le démarrage avec l’URL interne réussit également,
  sans publier de port malgré la présence du fichier complémentaire sur disque.

### Troisième correction de P1

Sur `33233ef8`, 416 tests ont réussi en 33,87 s. Le relecteur a clos R05.
Il a reproduit pour R02 une confusion entre publications IPv4 et IPv6,
ainsi qu’une tentative de connexion à un autre port due à l’environnement
du client PostgreSQL dans le conteneur.

Douze combinaisons ont été contrôlées avec les hôtes `127.0.0.1`, `[::1]`
et `localhost` face à quatre publications locales ou génériques. Les familles
opposées sont refusées. Le contexte Docker distant simulé est refusé.
Avec `PGHOST=127.0.0.1`, `PGHOSTADDR=127.0.0.1` et `PGPORT=1`, le client
ordinaire échoue sur le port 1. Le client isolé sur le socket du conteneur
réussit l’installation 002, la vérification, le drainage sans job actif,
les écritures du catalogue et un aller-retour transactionnel via le client
Python du catalogue fournisseur. La base témoin reste vide.

Les scripts de démarrage et de mise à jour ont terminé sur ce projet.
La sonde a ouvert sept connexions avec l’URL reçue par les sept commandes
hôte. Elles utilisent toutes `127.0.0.1:56199` et retrouvent le même
`system_identifier`, la même base, le même utilisateur et le même schéma
que sur le socket. Cette vérification porte sur le routage uniquement.

### Quatrième correction de P1

Sur `b3c3468c`, les 416 tests ont réussi en 33,00 s. La relecture a relevé
que le contrôle de santé de la recette précédente différait de celui du
projet. Avec le fichier Compose livré avant correction, PostgreSQL 18.7 Alpine
et `PGPORT=1` dans le fichier d’environnement, le serveur écoute sur 1 et
le conteneur se déclare sain. Le socket 5432 est absent.

Sur une base vierge avec le même environnement, le service impose maintenant
le port interne 5432. Le contrôle livré sonde explicitement la boucle locale
avec un environnement vide hormis le chemin des exécutables.
`docker compose up -d --no-deps --wait postgres` réussit. La requête SQL
confirme `cible|postgres|public|5432`, le port 1 ne répond plus. La même
instance passe l’amorçage 002 puis la vérification seule avec cinq profils.

Le relecteur indépendant a rendu **CLEAN** sur l’arbre
`ec7c3e22f9cb527469cfbfb5b4a1db7ef3bcc064`. Sous Windows, V01 valide la
compilation et 57 contrôles de gouvernance. V02 réussit sur PostgreSQL.
V03 donne 6 tests de catalogue et 27 tests HTTP réussis. V04 confirme
l’exécution Swiss et 8 tests sans Swiss. V16 donne 416 réussites en
34,93 s, sans échec ni test ignoré. Les scores de complexité Clippy
avant et après ne sont pas disponibles pour cette campagne.

# 2026-07-03 - Cardinalite upstream des maisons significatives LLM

Resume court:
- apres analyse du run public `9563c7ff-91e8-4bdb-b9cd-87871274f8d4` et
  du run LLM interne `56ea37fb-fa19-40dd-965d-d8e116876c4b`, le plafonnement
  local a deux maisons a ete retire de l'enrichissement `significant_houses`;
- le prompt natal reflete maintenant les maisons dominantes valides fournies
  par l'amont, sans recalcul ni cap local supplementaire.

Invariants de couche:
- le calculateur reste responsable de la cardinalite produit des maisons
  dominantes;
- la couche LLM ne fabrique pas de maison supplementaire et conserve la forme
  JSON interne existante: `house_number`, `theme_code`, `score`.

Commandes de verification:
- `cargo test -p astral_llm_api --test astral_llm_tests significant_houses_are_attached_to_prompt_payload`
- `cargo test -p astral_llm_api --test astral_llm_tests`

# 2026-06-30 - Enrichissement JSON theme natal interprete

Resume court:
- la reponse `natal_reading_v1` expose maintenant `chapters[].summary_sentence`,
  rempli par le provider quand disponible et complete deterministiquement cote
  serveur si absent;
- le JSON final expose `reading.calculation_reference` avec les valeurs deja
  presentes dans le payload calculateur: systeme zodiacal, coordonnees,
  systeme de maisons, reference d'ephemerides et precision si fournie;
- le prompt natal recoit un contexte `significant_houses` quand
  `dominant_houses` est deja disponible dans le payload, sans recalcul ni
  constante canonique;
- les schemas LLM publies ont ete regeneres via le test d'export existant.

Invariants de couche:
- l'enrichissement de sortie reste dans `astral_llm_application`; les types
  contractuels restent dans `astral_llm_domain`;
- aucune valeur canonique de reference astrologique n'est inventee dans le
  code: les champs sont recopies depuis le payload calculateur s'ils existent;
- les providers restent compatibles avec les anciennes sorties, car le serveur
  complete les resumes de chapitre avant validation finale applicative.

Commandes de verification:
- `cargo check -p astral_gateway -p astral_llm_application -p astral_llm_providers -p astral_llm_domain`
- `cargo test -p astral_llm_api --test astral_llm_tests`
- `cargo test -p astral_llm_api --test astral_llm_simplified_reading_tests`
- `cargo test -p astral_gateway --test gateway_natal_v2_tests`
- `cargo test -p astral_llm_api --test contracts_publish_tests`

# 2026-06-24 - Alignement de la langue de sortie sur la demande LLM

Resume court:
- la langue de sortie demandee pour le LLM est maintenant propagee depuis la
  requete jusqu'aux builders de projection et au payload natal, afin d'eviter
  les melanges de langues dans les `interpretive_hint` et textes publics;
- le chemin natal transporte `language_code` dans `NatalChartInput`,
  `EngineProjectionRequest` et `LlmProjectionBuildContext`, puis localise les
  aides textuelles du payload, des signaux, de l'hémisphère, des dignites
  accidentelles, des axes et du rulership;
- le service d'explanations natal cote LLM regroupe aussi les libelles selon
  la langue cible, avec regeneration si le cache contient encore une langue
  stale;
- le contrat `astro_engine_request_v1` accepte maintenant
  `projection.language_code` pour que la langue demandee traverse aussi les
  appels publics du calculateur;
- les tests de contrat engine et les tests payload ont ete mis a jour pour
  injecter explicitement `language_code: "en"` dans les initialiseurs de
  contexte de projection.

Invariants de couche:
- la langue de sortie est une donnee de requete, pas une constante cachee dans
  les couches metier;
- les valeurs par defaut conservent l'anglais quand aucun code n'est fourni,
  mais les chemins qui portent un code de langue doivent s'y conformer;
- le changement de contrat public est additive et optionnel: les anciennes
  requetes sans `projection.language_code` restent valides.

Commandes de verification:
- `cargo fmt`
- `cargo check -p astral_calculator`
- `cargo test -p astral_calculator --test payload_tests`
- `cargo test -p astral_calculator --test signals_tests`
- `cargo test -p astral_calculator --test idempotency_tests`
- `cargo test -p astral_calculator --test engine_contract_tests sample_engine_request_matches_schema`
- `cargo test -p astral_calculator --test natal_reuse_policy_tests`
- `cargo test -p astral_llm_application --test natal_explanations_tests`
- `cargo test -p astral_llm_api --test contracts_publish_tests`

Verification bloquee:
- `cargo test -p astral_calculator --test engine_contract_tests -- --test-threads=1`
  echoue localement sur `DATABASE_URL and PostgreSQL are required ... pool timed
  out while waiting for an open connection`.

# 2026-06-23 - Prompt natal: libelles publics resolus avant envoi au LLM

Resume court:
- le compilateur de prompt natal envoie maintenant au LLM des faits et blocs
  publics resolus en amont, avec remplacement des abreviations d'angles
  visibles (`MC`, `IC`, `ASC`, `DSC`) par leurs libelles canoniques;
- les instructions de generation precisent que cette expansion ne concerne
  que la prose publique et jamais les identifiants techniques (`fact_id`,
  `signal_key`, codes de preuve), afin d'eviter les citations de type
  `placement:Milieu du Ciel:...` ;
- les sorties qui publicisent encore un `fact_id` avant validation sont
  canonisees en amont via le catalogue DB, y compris pour les labels publics
  d'angles et de signes ;
- la barriere de secours cote prompt reste en place, mais la sanitation
  upstream limite les risques de fuite de termes techniques dans le texte
  prompt-facing;
- verification DB: `llm_astro_object_labels` contient deja les libelles
  publics pour `ascendant`, `descendant`, `mc` et `ic`; aucune table de
  correspondance supplementaire n'etait requise.

Invariants de couche:
- les identifiers techniques (`fact_id`, `kind_code`, `object_code`,
  `sign_code`) restent intacts dans les donnees internes;
- le prompt recoit des libelles publics resolus avant passage au LLM, tout en
  conservant les garde-fous de prompt existants;
- aucun nouveau mapping canonique en dur n'est introduit si la valeur existe
  deja dans la base.

Commandes de verification:
- `cargo fmt`
- `cargo test -p astral_llm_api --test astral_llm_injection_tests`
- `cargo test -p astral_llm_api --test prompt_golden_tests`

# 2026-06-23 - Isolation helper prompt golden LLM

Resume court:
- `tests/common/mod.rs` n'expose plus le helper `prompt_golden`, qui depend des
  crates LLM et ne doit pas etre compile par les tests `astral_calculator`;
- `tests/prompt_golden_support.rs` conserve l'inclusion directe du helper pour
  le target dedie `prompt_golden_tests`;
- correction des diagnostics rust-analyzer et Cargo causes par des imports LLM
  hors du crate `astral_llm_api`.

Invariants de couche:
- les helpers communs du calculateur ne prennent pas de dependance LLM;
- le test golden de prompt reste rattache au crate `astral_llm_api`;
- aucun contrat JSON public ni comportement runtime n'est modifie.

Commandes de verification:
- `cargo fmt --check`
- `cargo test -p astral_calculator --test aspects_tests --no-run`
- `cargo test -p astral_llm_api --test prompt_golden_tests --no-run`

# 2026-06-21 - Phase 2 typed position-context seam restoration

Resume court:
- `astral_calculator/src/domain/chart_facts.rs` redevient le point
  d'ownership des helpers `facts_json_for_calculated_position` et
  `facts_json_for_angle_position` ;
- `astral_calculator/src/astrology/ephemeris.rs` consomme ces helpers au lieu
  de porter localement le shaping `facts_json` ;
- un garde-fou de gouvernance verifie que les helpers de shaping restent sous
  `domain/chart_facts.rs`.

Invariants de couche:
- `astrology::ephemeris` reste focalise sur le calcul et l'assemblage des faits,
  pas sur le shaping payload-oriented du sous-contexte de position ;
- `domain/chart_facts.rs` reste l'unique bord `PositionFactContext <->
  facts_json` pour les positions calculees et les angles ;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo fmt --all`
- `cargo test -p astral_calculator --test position_fact_context_tests`
- `cargo test -p astral_calculator --test payload_shared_characterization_tests`
- `cargo test -p astral_calculator --test payload_tests`
- `cargo test -p astral_calculator --test runtime_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-TYPED-POSITION-CONTEXT-CLOSURE-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-TYPED-POSITION-CONTEXT-CLOSURE-2026-06-21.md`

# 2026-06-21 - Phase 5 canonical code cleanup and governance split preparation

Resume court:
- remplacement des constantes métier inline restantes dans les couches
  natal et horoscope par des constantes contractuelles ou des points de
  configuration centralisés ;
- extraction d'un helper privé `HoroscopeRuntimeContext` pour mutualiser le
  chargement des positions, du contexte chart, des objets supportés, des
  mappings thématiques et de l'orbe maximal entre calcul quotidien et
  période ;
- conservation du contrat JSON public et de la structure des façades.

Invariants de couche:
- les valeurs contractuelles publiques restent explicites au bord d'usage ;
- les fonctions d'orchestration ne refont plus le même chargement de contexte
  plusieurs fois ;
- aucune nouvelle surface publique large n'est ajoutée.

Commandes de verification:
- `cargo test -p astral_calculator --test position_fact_context_tests`
- `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`
- `cargo test -p astral_calculator --test runtime_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator --test refactor_governance_runtime_tests`
- `cargo test -p astral_calculator --test refactor_governance_review_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-GOVERNANCE-SPLIT-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-GOVERNANCE-SPLIT-2026-06-21.md`

## Explications calcul natal via jobs LLM (2026-06-24)

Le chemin async `/v1/jobs` du worker LLM prépare désormais les explications
neutres du calcul natal avant génération pour les lectures `natal_prompter`
issues d'un payload direct ou d'un calcul natal complet. Le bloc neutre est
injecté dans `astro_result.data.neutral_explanations` pour le prompt, et le bloc
public `explanations` est propagé dans l'enveloppe persistée du job afin que le
front puisse l'afficher sous `result.explanations`.

Invariants:

- Le calcul brut et le contrat `reading` restent inchangés.
- Les explications restent produites par le service applicatif existant
  `prepare_natal_explanations`; le worker ne duplique pas la logique métier.
- Les jobs simplifiés et horoscope ne changent pas de surface publique.

Verification:

```powershell
cargo test -p astral_llm_application --test integration_job_executor_tests
cargo check -p astral_llm_worker
cargo test -p astral_llm_api --test integration_jobs_tests
```

## Correction détection whole-sign Swiss Ephemeris (2026-06-21)

Cette correction évite une constante Rust canonique pour le système de maisons
`whole_sign`. Le code métier reste fourni par la base, puis l'adaptateur Swiss
Ephemeris le convertit vers `swiss_eph::safe::HouseSystem`; la branche de calcul
whole-sign s'appuie ensuite sur cette variante résolue, sans dupliquer le code
DB dans une constante applicative.

Verification:

```powershell
cargo fmt --check
cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests
```

# 2026-06-21 - Phase 1 typed position-context closure

Resume court:
- fermeture du point de serialisation inline restant dans
  `astral_calculator/src/astrology/ephemeris.rs` via les constructeurs
  `PositionFactContext::from_calculated_position` et
  `PositionFactContext::from_angle_position`;
- exposition d'accesseurs typés minimaux sur `ObjectPositionFact` pour
  `object_context` et `angle_context`;
- migration de `astral_calculator/src/features/natal/payload/build/house_axes.rs`
  hors des lectures directes `facts_json.get(...)` vers ces acces typés;
- mise a jour du railguard crate pour figer le gate Phase 1.
- les blobs JSON plus larges restent explicitement différes: le typage de
  `BasicSignal.evidence` et la structure detaillee de
  `signals[].evidence.placement_context.accidental_dignity_context[*].source`
  ne font pas partie de cette tranche.

Invariants de couche:
- `astrology::ephemeris` ne recompose plus inline la forme JSON des
  sous-contextes de position;
- `domain/chart_facts.rs` reste l'unique bord de conversion
  `PositionFactContext <-> facts_json` pour cette tranche;
- les builders payload peuvent encore reserialiser au bord, mais ne doivent
  plus relire `facts_json` comme source primaire pour les metadonnees d'objet
  et d'angle;
- les blobs `BasicSignal.evidence` et les sources detaillees de dignite
  accidentelle restent hors scope et doivent etre traites dans une vague
  distincte plutot que rouverts implicitement pendant la fermeture Phase 1;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo test -p astral_calculator --test position_fact_context_tests`
- `cargo test -p astral_calculator --test payload_shared_characterization_tests`
- `cargo test -p astral_calculator --test payload_tests`
- `cargo test -p astral_calculator --test runtime_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-TYPED-POSITION-CONTEXT-CLOSURE-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-TYPED-POSITION-CONTEXT-CLOSURE-2026-06-21.md`

# 2026-06-21 - Phase 4 split reference-system queries

Resume court:
- extraction des requetes `house_system`, `zodiacal_reference_system` et
  `coordinate_reference_system` de
  `astral_calculator/src/infra/db/runtime_queries/reference.rs` vers
  `astral_calculator/src/infra/db/runtime_queries/reference/systems.rs`;
- conservation des noms de methodes `RuntimeQueries` et des contrats des
  repositories existants;
- reduction du fichier hub `reference.rs` de 698 a 558 lignes sans changement
  de schema ni de contrat runtime.

Invariants de couche:
- tout le SQL reste sous `astral_calculator/src/infra/db`;
- aucune feature produit ni couche application ne recupere de logique SQL;
- le split est par capacite infra existante et ne cree pas de nouvelle facade
  publique;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator --test horoscope_builders_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-REFERENCE-SYSTEM-QUERY-SPLIT-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-REFERENCE-SYSTEM-QUERY-SPLIT-2026-06-21.md`

# 2026-06-21 - Phase 3 extraction ports horoscope-builder

Resume court:
- extraction des DTOs `HoroscopeServiceProfile`,
  `HoroscopeTimeSlotProfile`, `HoroscopePeriodProfile`,
  `HoroscopeScanProfileDefinition` et du trait `HoroscopeBuilderCatalog` vers
  `astral_calculator/src/application/ports/horoscope_builder.rs`;
- conservation de `astral_calculator::application::ports::*` comme chemin
  compatible via re-export depuis le facade `ports.rs`;
- reduction de `application/ports.rs` de 428 a 380 lignes sans toucher aux
  autres familles de ports.

Invariants de couche:
- les contrats de builder horoscope ont une responsabilite applicative
  dediee;
- `application` n'importe toujours ni `features::*` ni `infra/db`;
- les consommateurs existants gardent leur chemin d'import stable;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo test -p astral_calculator --test horoscope_builders_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-HOROSCOPE-BUILDER-PORTS-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-HOROSCOPE-BUILDER-PORTS-2026-06-21.md`

# 2026-06-21 - Phase 2 follow-up tests inline retires

Resume court:
- suppression du module `#[cfg(test)]` inline dans
  `astral_calculator/src/infra/db/horoscope_repository.rs`;
- ajout d'un garde-fou dans `tests/refactor_governance_tests.rs` qui interdit
  `#[cfg(test)]` et `#[test]` sous `astral_calculator/src`;
- ajout d'un garde de gouvernance qui verifie que le decode `included_days`
  reste au bord repository et conserve une erreur contextualisee.

Invariants de couche:
- les tests de comportement restent sous le repertoire racine `tests/`;
- la production `src/**/*.rs` ne contient plus de tests inline;
- le decode JSON `included_days` reste limite au repository DB;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo test -p astral_calculator --test horoscope_builders_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-TYPED-INCLUDED-DAYS-2026-06-21-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-TYPED-INCLUDED-DAYS-2026-06-21-followup-1.md`

# 2026-06-21 - Phase 2 included_days type a la frontiere applicative

Resume court:
- `HoroscopePeriodProfile.included_days` est maintenant type en
  `Option<Vec<String>>` dans `astral_calculator/src/application/ports.rs`;
- `astral_calculator/src/infra/db/horoscope_repository.rs` decode une seule
  fois le JSON `included_days` au bord adaptateur et remonte une
  `RuntimeError::InvalidRuntimeTable` contextualisee si la donnee est invalide;
- `astral_calculator/src/features/horoscope/builders.rs` consomme des jours
  deja types et ne decode plus `serde_json::Value` pour `included_days`;
- `tests/refactor_governance_tests.rs` ajoute un garde-fou pour empecher le
  retour du decode JSON dans le builder horoscope.

Invariants de couche:
- aucun champ applicatif `included_days` n'expose encore `serde_json::Value`;
- le decode JSON `included_days` reste limite a `infra/db`;
- le builder horoscope ne transforme plus lui-meme un blob JSON en
  `Vec<String>`;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo test -p astral_calculator --test horoscope_builders_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-TYPED-INCLUDED-DAYS-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-TYPED-INCLUDED-DAYS-2026-06-21.md`

# 2026-06-21 - Phase 1 execution transitoire partagee

Resume court:
- ajout de `astral_calculator/src/application/transient_chart.rs` comme seam
  applicatif unique pour muter un `NatalChartInput` de base, fixer la date UTC
  cible et declencher `calculate_chart` pour les flux transitoires non natals;
- migration de `src/features/simplified/service.rs` vers ce seam pour le
  chemin `ANGULAR_SCOPE`;
- migration des parcours `daily` et `period` de
  `src/features/horoscope/application/horoscope_service.rs` vers ce seam;
- conservation du preload partage existant dans
  `astral_calculator/src/application/chart_context.rs`.

Invariants de couche:
- les flux `simplified` et `horoscope` ne reclonent plus localement un
  `NatalChartInput` avant l'appel direct a `calculate_chart`;
- le seam partage vit sous `astral_calculator/src/application/` et reste
  neutre, sans import feature ou infrastructure;
- les filtres/metriques propres a chaque produit restent dans les services de
  feature;
- aucun contrat JSON public n'est modifie par cette tranche.

Commandes de verification:
- `cargo test -p astral_calculator --test runtime_tests`
- `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-SHARED-TRANSIENT-CHART-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-SHARED-TRANSIENT-CHART-2026-06-21.md`

# 2026-06-21 - Phase 1 chart-context partage non natal

Resume court:
- ajout de `astral_calculator/src/application/chart_context.rs` comme seam
  applicatif unique pour charger `reference_version_id`, `chart_objects`,
  `aspect_definitions`, `house_system` et `calculation references` des flux
  non natals;
- migration de `src/features/simplified/service.rs` vers
  `load_default_chart_context`;
- migration des parcours `daily` et `period` de
  `src/features/horoscope/application/horoscope_service.rs` vers
  `load_chart_context`;
- ajout des tests de loader associes et cloture de la double trace review pour
  cette sous-vague.

Invariants de couche:
- les flux non natals `simplified` et `horoscope` ne reconstituent plus
  localement la sequence `active_chart_objects` + `aspect_definitions` +
  `house_system` + `load_calculation_reference_data`;
- le preload partage vit sous `astral_calculator/src/application/`, jamais
  sous une feature produit;
- aucune importation `crate::features::*` n'apparait dans le seam
  `application/chart_context.rs`;
- aucun contrat JSON public ni semantique transit runtime n'est modifie par
  cette vague.

Commandes de verification:
- `cargo test -p astral_calculator --test calculation_reference_loader_tests`
- `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`
- `cargo test -p astral_calculator --test runtime_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-SHARED-NON-NATAL-CHART-CONTEXT-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-SHARED-NON-NATAL-CHART-CONTEXT-2026-06-21.md`

# 2026-06-21 - fermeture Phase 1 de la surface de compatibilite calculator

Resume court:
- completion de `P1-T3` apres `P1-T1`/`P1-T2` avec remplacement des imports
  `astral_calculator::{config,db,ephemeris}` restants dans
  `astral_calculator_http/src` par les chemins canoniques
  `bootstrap::{env,db}` et `astrology::ephemeris`;
- remplacement des wildcard re-exports de `astral_calculator/src/domain/mod.rs`
  par des `pub use` explicites pour garder une facade stable mais auditable;
- durcissement de la gouvernance pour interdire les aliases racine deprécies
  dans `astral_calculator_http/src`;
- mise a jour des railguards et cloture de la trace review pour cette sous-vague
  de frontieres.

Invariants de couche:
- les aliases compatibilite du crate root restent reserves a la compatibilite
  publique et ne doivent plus etre utilises par les crates du workspace;
- `astral_calculator_http` importe le calculateur via les chemins canoniques
  `bootstrap::{db,env}` et `astrology::ephemeris`;
- `astral_calculator/src/domain/mod.rs` reste une facade explicite, sans
  `pub use ...::*;`;
- aucun contrat JSON public, endpoint HTTP ou comportement runtime n'est modifie
  par cette fermeture Phase 1.

Commandes de verification:
- `cargo fmt --check`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator --test deprecated_root_alias_compat_tests`
- `cargo test -p astral_calculator --test natal_reuse_policy_tests`
- `cargo test -p astral_calculator --test runtime_identity_bootstrap_tests`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`
- `cargo test -p astral_calculator`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-PHASE1-COMPAT-SURFACE-CLOSURE-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-PHASE1-COMPAT-SURFACE-CLOSURE-2026-06-21.md`

# 2026-06-19 - nettoyage repo-wide des tests sur aliases racine deprécies

Resume court:
- remplacement des derniers usages internes de
  `astral_calculator::{catalog,db,config,cli,dignities,ephemeris,facts,idempotency,aspects}`
  dans `tests/` par les chemins canoniques;
- extension du garde-fou `internal_sources_do_not_use_historical_root_aliases`
  a la suite `tests/`;
- conservation explicite de la compatibilite publique via un test dedie
  `tests/deprecated_root_alias_compat_tests.rs`.

Invariants de couche:
- aucun code interne de `astral_calculator/src` ni test interne ordinaire ne
  doit utiliser les aliases racine deprécies;
- les aliases publics deprécies restent exposes pour compatibilite externe
  progressive;
- la compatibilite legacy doit etre isolee dans des tests dedies et non dans
  les suites fonctionnelles courantes;
- aucun contrat JSON public ni comportement runtime n'est modifie.

Commandes de verification:
- `cargo test -p astral_calculator --test deprecated_root_alias_compat_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-DEPRECATED-ROOT-ALIASES-TEST-CLEANUP-2026-06-19.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-DEPRECATED-ROOT-ALIASES-TEST-CLEANUP-2026-06-19.md`

# 2026-06-19 - ports/builders/fail-fast: fermeture des findings restants

Resume court:
- suppression de la derniere dependance descendante `application -> runtime`
  dans `features/natal/application/NatalCalculationService`, qui importe
  desormais directement `crate::features::natal::validate`;
- durcissement de la gouvernance pour interdire `crate::runtime` dans les
  services applicatifs `engine/application`,
  `features/{natal,horoscope,simplified}/application`;
- `tests/engine_contract_tests.rs` passe en vrai fail-fast DB: les helpers
  runtime ne retournent plus `Option`, et l'absence de PostgreSQL ou d'un
  profil DB valide echoue explicitement, avec une seule tentative de chargement
  des profils DB par process de test;
- clarification du workflow host: `docker-compose.yml` reste inchange, le port
  PostgreSQL est expose uniquement via l'override
  `docker-compose.dev-db-port.yml`, avec un `DATABASE_URL` atteignable depuis le host.

Invariants de couche:
- aucun service applicatif ne depend de `crate::runtime`; les validations
  canoniques sont importees depuis leur module metier source;
- les suites non DB restent executables sans prerequis externes;
- les suites DB echouent explicitement si PostgreSQL n'est pas accessible ou si
  le referentiel DB n'est pas charge;
- aucun contrat JSON public, route HTTP ou API metier publique n'est modifie;
- les ports applicatifs introduits (`ReferenceSystemCatalog`,
  `HoroscopeBuilderCatalog`, `ProjectionCatalog`) restent inchanges;
- l'exposition du port PostgreSQL reste opt-in via
  `docker compose -f docker-compose.yml -f docker-compose.dev-db-port.yml up -d postgres`.

Commandes de verification:
- `cargo fmt --check`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator --test horoscope_builders_tests`
- `cargo test -p astral_calculator --test engine_contract_tests -- --test-threads=1`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`

Preparation DB host:
- `docker compose -f docker-compose.yml -f docker-compose.dev-db-port.yml up -d postgres`
- verifier `.env` avec un `DATABASE_URL` atteignable depuis le host, par
  exemple `postgres://...@localhost:${POSTGRES_PORT:-5432}/...`
- si necessaire, charger le referentiel via
  `python scripts/import_json_db_to_postgres.py`

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-PORTS-BUILDERS-FAILFAST-2026-06-19.md`
- `docs/reviews/astral_calculator_refactor/REV-PORTS-BUILDERS-FAILFAST-2026-06-19-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-PORTS-BUILDERS-FAILFAST-2026-06-19.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-PORTS-BUILDERS-FAILFAST-2026-06-19-followup-1.md`

# 2026-06-18 - `llm_projection_natal_v1` labels projection DB-backed sans rupture de contrat

Resume court:
- remplacement des derniers labels canoniques hardcodes de
  `engine/projection/clean_text.rs` par des references runtime chargees depuis
  la DB ou un seed strictement equivalent de test;
- ajout du referentiel leger `astral_projection_label_definitions` pour les
  familles projection non couvertes par `astral_houses`,
  `astral_angle_points`, `astral_object_motion_states`,
  `astral_accidental_dignity_condition_definitions` et
  `astral_essential_dignity_rules`; il porte notamment les formes publiques
  projection `angle_display`, `axis_balance` et `motion_display`;
- introduction d'un resolver unique `ProjectionTextCatalog` construit une fois
  par appel de `build_llm_projection_natal_v1`;
- absence de nouveau contrat public: `natal_structured_v14` et
  `llm_projection_natal_v1` conservent leur shape JSON.

Invariants de couche:
- tout texte canonique projection requis doit venir d'un referentiel runtime;
- aucune humanisation canonique ne retombe sur `replace('_', " ")`,
  `title_case_sign` ou un fallback silencieux lorsqu'une reference DB est
  attendue;
- `InvalidProjectionLabelDefinition` couvre les absences de labels projection,
  references maisons, angles, mouvements et conditions accidentelles;
- les utilitaires purement techniques restent en code
  (`importance_label`, `limit_keywords`, `clean_semantic_tags`,
  `push_unique`, filtrage technique des keywords);
- `EngineFacadeService::calculate_natal_engine` charge explicitement les
  references runtime necessaires avant `build_engine_response`.

Commandes de verification:
- `cargo fmt`
- `cargo test -p astral_calculator --test projection_label_catalog_tests`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`
- `cargo test -p astral_llm_api --test contracts_publish_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-CLEAN-TEXT-DB-LABELS-2026-06-18.md`
- `docs/reviews/astral_calculator_refactor/REV-CLEAN-TEXT-DB-LABELS-2026-06-18.md`

# 2026-06-18 - `natal_structured_v14` reasons typees et referentielles

Resume court:
- rupture de contrat payload de `natal_structured_v13` vers
  `natal_structured_v14` pour remplacer les `reasons: Vec<String>` par
  `reason_details: Vec<BasicProjectionReason>` sur les blocs de dominantes et
  d'axes;
- introduction du type domaine `BasicProjectionReason` et du referentiel DB
  `astral_projection_reason_definitions`, seed via `json_db/` et charge par
  `BasicPayloadCatalog`;
- suppression des codes combinatoires payload/projection
  (`jupiter_exaltation`, `sun_luminary_in_house`, etc.) au profit de
  `reason_code` + attributs structures;
- conservation du contrat public `llm_projection_natal_v1`: seule la forme du
  payload brut/audit change;
- rendu LLM reconstruit a partir des templates de definitions referentielles,
  sans fallback metier silencieux en runtime.

Invariants de couche:
- aucune constante canonique de reason ne vit hors du referentiel DB ou du seed
  strictement identique de `test_catalog()`;
- les builders natal produisent des raisons typees, sans concatener de codes
  metier lisibles par le LLM;
- la validation payload rejette toute `reason_code` inconnue, inactive ou
  incomplete selon les `requires_*` du catalogue, ainsi que toute duplication
  structurelle dans `reason_details`;
- la projection LLM consomme uniquement `reason_details` et des definitions
  chargees depuis le catalogue, sans connaissance specifique de combinaisons
  `object + dignity` ou `luminary + house`;
- `llm_projection_natal_v1` reste stable; les goldens et schemas payload
  courants basculent vers `natal_structured_v14`.

Commandes de verification:
- `cargo fmt`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`
- `cargo test -p astral_llm_api --test contracts_publish_tests`
- `cargo test -p astral_calculator --test refactor_governance_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-PROJECTION-REASONS-V14-2026-06-18.md`
- `docs/reviews/astral_calculator_refactor/REV-PROJECTION-REASONS-V14-2026-06-18.md`

Cloture DB + HTTP smoke:
- seed JSON DB revalide via `python scripts/import_json_db_to_postgres.py`;
- table `astral_projection_reason_definitions` presente dans PostgreSQL apres
  import;
- `18` reasons actives verifiees dans le referentiel charge;
- `GET /health/ready` retourne un etat pret;
- `GET /v1/reference/status` confirme `database=true` et
  `references=true`;
- smoke HTTP `POST /v1/internal/calculations/natal` confirme
  `natal_structured_v14`, la presence de `reason_details`, l'absence des
  anciens marqueurs string legacy, et la stabilite du contrat
  `llm_projection_natal_v1`.

# 2026-06-18 - `astral_calculator` suppression des wrappers racine legacy

Resume court:
- suppression immediate des anciens modules racine `natal`, `simplified` et
  `horoscope`;
- suppression des wrappers internes `features/natal/aspects` et
  `features/natal/ephemeris`;
- rupture assumee de l'API Rust publique
  `astral_calculator::{natal,simplified,horoscope}`;
- chemins canoniques obligatoires: produits sous
  `astral_calculator::features::{natal,simplified,horoscope}` et calculs
  reutilisables sous `astral_calculator::astrology::{aspects,ephemeris}`;
- conservation des re-exports top-level existants
  `astral_calculator::{aspects,ephemeris,catalog,dignities}`.

Invariants de couche:
- aucun nouveau dossier racine `src/{natal,simplified,horoscope}`;
- aucun nouveau wrapper `features/natal/{aspects,ephemeris}`;
- les contrats JSON publics et routes HTTP restent inchanges;
- les features produit restent des orchestrateurs, sans accueillir de calculs
  astrologiques reutilisables.

Commandes de verification:
- `cargo fmt`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`
- `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`

Review:
- `docs/reviews/astral_calculator_refactor/REV-ROOT-FEATURE-WRAPPERS-REMOVAL-2026-06-18.md`

# 2026-06-17 - `astral_calculator` refacto physical features namespace

Resume court:
- deplacement physique des orchestrateurs produit sous `astral_calculator/src/features/`:
  `natal`, `simplified`, `horoscope`;
- wrappers racine historiques `natal`, `simplified` et `horoscope` supprimes
  le 2026-06-18;
- maintien des contrats publics `astral_calculator::features::*`,
  les anciens chemins `astral_calculator::{natal,simplified,horoscope}` etant
  retires de l'API Rust publique;
- durcissement du test de gouvernance pour verifier la presence de
  `src/features/{natal,simplified,horoscope}`, l'absence d'appels internes au
  wrapper legacy `calculate_natal` et l'absence d'import de details `natal`
  depuis `simplified` ou `horoscope`.

Invariants de couche:
- les features produit orchestrent les contrats, repositories, calculateurs
  `astrology::*` et assemblages de sortie;
- les calculs astrologiques reutilisables restent sous `astrology/`;
- `domain` conserve les types metier stables et ne depend pas d'`infra`;
- `infra/db` reste le seul emplacement des details SQLx;
- les wrappers legacy supprimes ne doivent pas etre recrees.

Commandes de verification:
- `cargo fmt`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`

Review:
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-004-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-005-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-006-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-007-adversarial.md`
- `docs/reviews/astral_calculator_refactor/REV-PHYSICAL-FEATURES-adversarial.md`

# 2026-06-17 - `astral_calculator` refacto feature boundaries W0-W4

Resume court:
- creation du module canonique `astral_calculator/src/astrology/` pour les calculs communs `aspects` et `ephemeris`;
- suppression le 2026-06-18 des anciens chemins publics `natal::aspects` et
  `natal::ephemeris`, remplaces par `astrology::aspects` et
  `astrology::ephemeris`;
- migration des appels internes vers `crate::astrology::*` et `EphemerisEngine::calculate_chart`;
- ajout des noms canoniques neutres horoscope `calculate_horoscope_daily`, `calculate_horoscope_period`, `calculate_horoscope_period_from_positions` et `calculate_horoscope_period_from_transits`;
- conservation des anciens noms publics horoscope `*_natal` comme wrappers de compatibilite.

Invariants de couche:
- `natal`, `simplified` et `horoscope` restent des orchestrateurs produit;
- les calculs astrologiques reutilisables vivent sous `astrology/`, pas sous une feature produit;
- aucune dependance `domain -> infra`;
- aucun `PgPool`, `connect_from_env`, `block_on` ou `run_blocking` dans les couches metier verrouillees par test;
- aucun import des anciens chemins racine natal pour les calculs communs depuis
  `simplified` ou `horoscope`;
- les champs contractuels publics contenant `natal` dans horoscope restent inchanges.

Commandes de verification:
- `cargo fmt`
- `cargo test -p astral_calculator --test refactor_governance_tests`
- `cargo test -p astral_calculator`
- `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`
- `cargo test -p astral_calculator_http --test astral_calculator_http_tests`

Reviews:
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W00-plan.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W00-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W00-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W01-plan.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W01-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W01-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W02-plan.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W02-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W02-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W03-plan.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W03-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W03-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W04-plan.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W04-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-W04-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-GLOBAL-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-001-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-002-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-IMPLEMENTATION-003-adversarial.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-FINAL.md`

# 2026-06-17 - `astral_calculator` refacto boundary / governance wave

- Remplace les alias de `domain/references.rs` vers `infra::db::models` par de vrais types domaine pour les references centrales (`ChartObject`, `AspectDefinition`, `HouseSystem`, `SignReference`, `HouseReference`, `MotionStateReference`, `HorizonPositionReference`, `AnglePointReference`, `DomicileRulerReference`, `InterpretationSignalRow`).
- Rebranche les repositories infra sur ces types domaine pour les lectures de references et les rows de signaux persistes, sans changer les contrats JSON publics.
- Retire les imports directs `crate::infra::db::models::*` depuis `natal`, `simplified` et les couches de projection concernées.
- Ajoute un test de gouvernance racine dans [`tests/refactor_governance_tests.rs`](../tests/refactor_governance_tests.rs) et l’enregistre dans `astral_calculator/Cargo.toml`.
- Rebranche `engine/calculation_refs.rs`, `engine/env.rs` et `main.rs` sur des repositories injectes et async pour conserver les resolutions canoniques depuis la DB sans `block_on`.
- Convertit `horoscope/builders.rs` et ses tests en async pour supprimer le pont DB synchrone legacy.
- Conserve `engine/projection/profiles.rs` comme helper async sur `ProjectionRepository`, sans ouverture DB locale.
- Verification executee:
  - `cargo test -p astral_calculator`
  - `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests`
  - `cargo test -p astral_calculator --test refactor_governance_tests`

# Implementation du payload moteur route basic

## Workspace Cargo

Le depot est un workspace (`Cargo.toml` racine) avec les crates :

- `astral_calculator` : moteur de calcul, payloads, engine 4A, projection LLM
  (construction JSON) ;
- `astral_llm` : gateway LLM astrologique (service HTTP independant du moteur).
  Crates : `astral_llm_domain`, `astral_llm_application`, `astral_llm_providers`,
  `astral_llm_infra`, `astral_llm_api`. Voir `Astral_llm_implementation.md`.

Commandes depuis la racine : `cargo run -p astral_calculator`, `cargo test -p
astral_calculator`, `cargo run -p astral_llm_api`, `cargo test -p astral_llm_api
--test astral_llm_tests`. Tests d'integration dans `tests/` (racine depot).

Ce document decrit l'implementation actuelle du payload moteur route par
`product_code = "basic"` dans le binaire Rust `astral_calculator`.

## Note horoscope

- 2026-06-11 : le pipeline horoscope period `next_7_days_natal` introduit `semantic_brief_v2` comme chemin actif uniquement pour `horoscope_premium_next_7_days_natal`. Free et basic 7 days restent en `legacy_v1` selon le brief initial Premium-only. Rust calcule, score et structure les faits, le LLM redige la sortie publique `horoscope_period_response`, et le postprocess V2 reste limite au nettoyage technique. La review adversariale a verrouille le contrat Premium-only, les cles exactes du brief, les materiaux de periode pour `week_overview`, les fenetres atomiques, `evidence` top-level uniquement, `astrologer_persona` toujours present et nullable, la compat langue, l'absence de fallback langue dans le prompt V2, le retry qualite cible et l'absence de prose publique ajoutee par Rust en V2. `semantic_brief_v2` est un input de redaction interne, jamais un contrat UI ; l'UI consomme uniquement `$.result.reading`. Suivi detaille : `docs/horoscope_period_v2_migration.md`.

Le cadrage du futur module horoscope est documente dans
[`docs/HOROSCOPE_IMPLEMENTATION.md`](HOROSCOPE_IMPLEMENTATION.md). Les
developpements horoscope doivent s'y referer pour l'architecture, les contrats,
le scoring, l'orchestration async et les railguards. Ce document Basic ne porte
que l'articulation historique avec le payload moteur natal/basic.

Le service period `horoscope_basic_next_7_days_natal` est egalement documente
dans `docs/HOROSCOPE_IMPLEMENTATION.md`; ce fichier ne duplique pas son contrat.

Le service `horoscope_free_next_7_days_natal` est une projection Free compacte
du meme moteur period. Il est `active`, utilise `next_7_days`,
`free_compact` et `daily_noon_7_days`, puis publie uniquement `summary`,
`dominant_theme`, `key_days` (libelle front "Jours a retenir"), `advice`,
`watch_summary`, `evidence_summary` et `quality`. Il n'expose jamais
`daily_timeline`, `best_days`, `watch_days`, windows, `domain_sections` ou
`strategy`, et son payload d'interpretation ne transmet pas de `daily_plans`
recopiables au writer. Les tests sont regroupes dans
`scripts/test_horoscope_free_next_7_days_fake.ps1`, inclus dans
`scripts/test_horoscope_period_all.ps1`, avec goldens sous `tests/golden/` et
reviews sous `docs/reviews/horoscope_free_next_7_days/`.
Les garde-fous Free imposent une sortie publique compacte entre 140 et 450 mots
sur plusieurs profils de calcul, enrichissent `watch_summary.status = "none"`
avec une marge d'observation concrete sans `evidence_keys`, et refusent les
`key_days` qui reprennent le vocabulaire Premium de meilleurs jours, fenetres ou
creneaux favorables. Les `key_days` restent donc des reperes utiles, avec une
raison suffisamment explicite, sans devenir des `best_days` deguises.

Le reprocessing centralise des reponses horoscope daily conserve les formes de
contrat par service. Le fallback `advice` a la racine est reserve aux payloads
daily compacts sans `slots`, `timeline`, `best_slots` ou `watch_slots`; il ne
doit pas etre ajoute au service Basic
`horoscope_basic_daily_natal_3_slots`, qui expose les conseils uniquement dans
`slots[]`. Les champs techniques de preuve (`*_key`, `*_keys`) sont exclus des
normalisations typographiques afin de conserver les valeurs exactes attendues par
les gardes d'evidence. Les tests
`text_reprocessing_horoscope_basic_daily_does_not_add_root_advice`
et `text_reprocessing_public_text_processors_preserve_technical_fields`
verrouillent cette non-regression.

La version Premium period `horoscope_premium_next_7_days_natal` est une extension
du flux horoscope period, pas du payload route basic natal historique. Elle
reutilise `horoscope_period_natal_request`, impose ses profils depuis le
catalogue (`premium_rich`, `six_hour_7_days`) et ajoute windows/strategy dans la
couche application. Le calculateur continue de produire uniquement des faits.
Depuis le durcissement real E2E, ce service exige des champs UTC normalises,
refuse les sources/provider fake dans le script reel et expose des libelles
publics francais au lieu des `theme_code` internes. Les tonalites publiques
viennent exclusivement des labels actifs `horoscope_tone_labels` et sont
reinjectees depuis les `daily_plans`, sans conserver les tons inventes par le
provider. Les aspects period nommes sont bornes par le referentiel
`horoscope_orb_weight_bands`; un aspect trop large devient un fait de contexte
non aspecte. En E2E reel, la longueur publique respecte les bornes
`target_words_min`, `target_words_max` et `hard_limit_words` du profil
`basic_standard`, avec post-traitement de complementation ou condensation avant
rejet. Le payload period interne utilise des scores discriminants, des tonalites
diversifiees par evenement, des `key_days` limites aux pics nets, des
`best_days` qualitativement distincts, des `watch_days` uniquement lorsqu'une
vraie tension existe, et `watch_summary.status = "none"` quand aucun point de
vigilance ne ressort. Pour Premium period V1.1, une absence de tension forte
mais avec signaux exploitables produit une vigilance douce `status = "low"` et
des `watch_windows` evidencées ; `best_days` peut rester a deux dates si aucune
troisieme date suffisamment nette ne ressort. Les preuves period portent des hints de personnalisation
natale issus de `horoscope_natal_focus_labels`, les domaines publics couvrent 2
a 4 themes scores, les `daily_plans` portent une variation lexicale, les faits
de contexte ont des orbes nulles et `fallback_reason: null` hors fallback
explicite.
Les hints internes de personnalisation period (`summary_hint`, `advice_hint`,
`personalization_hint`, `natal_focus_hint`) ne sont pas du texte public : les
post-traitements les transforment en prose utilisateur et les guards refusent
toute fuite d'instruction interne ou phrase tronquee.
La sortie period publique refuse aussi le meta-discours de personnalisation
(`conseil generique`, `cette nuance reste liee`, `la lecture relie`,
`zones natales activees`, `le point d'appui concerne`, etc.) et les deux-points
sans espacement francais.

## Objectif

Etat courant au 2026-06-04 : le moteur Rust reste dans le perimetre du calcul
astrologique et des cles d'interpretation. Le payload route basic expose les
faits calcules, les contextes astrologiques, les dignites essentielles et
accidentelles (MVP), les orbes d'aspects majeurs canoniques (3F), les angles,
les dominantes, le contexte de rulership, les signaux actifs et `reading_plan`.

Les instructions destinees a un LLM sont hors perimetre et ne sont plus produites
dans le JSON de sortie. Cela inclut `llm_handoff_contract`, `drafting_plan`,
`writing_contract`, les champs publics `writing_guidance` et les
`aspect_context.writing_guidance`. Les schemas, goldens, scripts de verification
et validations runtime ont ete alignes sur ce contrat allege.

Les anciennes sections qui mentionnent `drafting_plan`, `llm_handoff_contract`
ou `writing_guidance` doivent etre lues comme historique de conception remplace
par cette mise a jour. La couche qui gere le LLM est desormais responsable de la
langue cible, du ton, du format de sortie, des consignes de redaction et des
regles d'evitement.

L'etape 1A a transforme le payload technique initial en payload moteur
exploitable par une couche applicative separee.

L'etape 1B enrichit le payload avec des signaux semantiques Basic : themes, tags,
poids de source et premiers signaux agreges. Le runtime ne produit pas une
interpretation finale.

L'etape 1C ajoute une deduplication de signaux et un plan de lecture Basic. Quand
un cluster actif represente deja plusieurs placements, ses sources secondaires
sont persistees en `merged` au lieu de remonter comme signaux actifs autonomes.
Le payload final expose aussi `reading_plan`, une sequence de slots qui regroupe
les signaux actifs sans imposer de consigne de redaction.

L'etape 2A enrichit les placements sans transformer le payload en dump de faits
runtime.
Chaque position conserve son role de preuve structuree, mais elle porte
maintenant le contexte utile du signe, de la maison, de l'objet et du mouvement.
Ces contextes alimentent aussi les signaux de placement, les tags semantiques et
une legere ponderation de priorite.

L'etape 2B ajoute un moteur MVP de dignites essentielles. Le payload expose une
liste top-level `dignities`, les positions concernees portent un
`dignity_context`, les placements actifs sont enrichis par leurs dignites et des
signaux `dignity:*` sont produits uniquement pour les dignites majeures
significatives. Les etats retrogrades gardent leur role de contexte de
placement, mais les consignes redactionnelles publiques ont ete retirees du
payload moteur courant.

L'etape 2C ajoute une couche interpretative controlee aux aspects. Les signaux
`aspect:*` ne portent plus seulement la geometrie, l'orbe, la phase et la force :
ils exposent aussi `aspect_context`, construit depuis `astral_aspect_profiles`,
`astral_aspect_interpretive_effects` et `astral_interpretive_valence`. Cette
couche separe la valence principale (`primary_valence`) des modificateurs
d'intensite (`intensity_modifier`) comme `amplifying`, ajoute une qualite
dynamique (`flow`, `tension`, `intensification`, etc.) et enrichit les tags et
les indices interpretatifs non prescriptifs.

L'etape 2D ajoute une synthese top-level `chart_emphasis` qui classe les
dominantes de signe, de maison et d'objet a partir des placements, clusters,
dignites et aspects forts deja calcules. Elle fournit une hierarchie quantifiee
et auditable avant toute synthese externe.

L'etape 2D.1 projetait historiquement cette synthese dans un plan de redaction.
Dans le payload moteur courant, les dominantes restent disponibles dans
`chart_emphasis` et peuvent etre referencees par une couche LLM externe, sans
champ de consigne redactionnelle produit par le runtime Rust.

L'etape 2C.1 enrichit ensuite `interpretive_hint` des aspects avec cette meme
couche interpretative. Le hint reste court et template, mais il ne dit plus
seulement que deux objets sont connectes par un aspect : il nomme l'effet
lisible de l'aspect, par exemple un flux de soutien, une tension active, une
polarite a equilibrer ou un contact amplifiant. Si une valence principale et un
modificateur d'intensite coexistent, le hint conserve la valence comme lecture
principale et ajoute l'intensification comme nuance.

L'etape 2E ajoute les quatre angles natals Basic : Ascendant, Descendant,
Midheaven / MC et IC. Le runtime les calcule depuis Swiss Ephemeris, les expose
comme faits structures top-level `angles`, genere des signaux `angle:*`, ajoute
l'Ascendant au slot `core_identity` et utilise le MC comme facteur de contexte
public plus secondaire. Les metadonnees d'angle viennent de `astral_angle_points`
et des objets `astral_chart_objects` associes, pas d'un mapping code.

L'etape 2E.1 retire le mapping de themes de maisons code en dur. Les
`theme_code` des maisons sont maintenant portes par `astral_houses.theme_code`,
relus dans `HouseReference`, ajoutes a `house_context` et utilises par les
signaux, les tags et `chart_emphasis.dominant_houses`.

L'etape 2E.2 traite les axes Ascendant-Descendant et MC-IC comme des axes
structurels, pas comme des aspects interpretatifs ordinaires. La detection
d'aspects ignore maintenant une opposition lorsque les deux positions portent
un `angle_context` reciproque sur le meme axe. L'agregation Basic ignore aussi
les aspects deja marques `is_structural_axis` pour eviter de regenerer un
signal `aspect:*` actif depuis une source d'audit. Enfin, le payload exclut ces
anciens signaux du slot `main_tension_or_support` et de la raison
`strong_aspect_participant`, afin que l'axe natal n'ecrase pas les vrais aspects
dynamiques du theme.

La revue adversariale de 2E.2 a corrige deux regressions observees sur un
payload produit par l'application : les codes courts `asc` / `dsc` sont resolus
vers les codes objets longs dans `angles[].opposite_angle_code`, et les anciens
signaux d'axe non marques sont rejetes a partir des paires d'angles qui
partagent le meme `axis`. Le builder supprime aussi les slots de lecture qui
n'ont plus aucune source primaire apres deduplication, afin de ne pas produire
de section vide.

L'etape 2E.3 preserve les vrais aspects dynamiques apres l'exclusion des axes
structurels. Les aspects angle-angle restent exclus du payload route basic comme
dynamiques representatives, qu'ils soient l'axe Ascendant-Descendant, l'axe
MC-IC, ou un autre aspect entre deux angles. Les aspects forts planete-planete
et planete-angle restent en revanche eligibles. Le filtrage preserve d'abord une
tension forte non structurelle si elle existe ; si aucune tension forte n'est
disponible mais qu'un aspect fort planete-planete ou planete-angle existe, il
preserve le meilleur aspect fort disponible afin que `main_tension_or_support`
ne disparaisse pas artificiellement.

L'etape 3A ajoute le premier enrichissement global avant synthese externe avec
`chart_context` et `positions[].visibility_context`. Le payload expose
desormais le cadre technique du theme natal, un contrat de projection
(evolue jusqu'au contrat courant `natal_structured_v13`), les contraintes de
fiabilite, la secte deduite du Soleil
et une synthese d'hemisphere. Chaque position porte aussi sa position
d'horizon (`above_horizon`, `below_horizon` ou `on_horizon`), l'ID canonique
issu de `astral_horizon_positions`, une source d'audit et le flag de visibilite
local. Depuis 3A.1, l'engine Swiss Ephemeris calcule l'altitude topocentrique
vraie des corps mobiles via un calcul equatorial topocentrique et `swe_azalt`.
Les angles recoivent aussi `horizon_position_id` depuis le meme referentiel,
mais gardent `altitude_deg = null` car leur contexte d'horizon vient de leur
nature geometrique. Pour les corps non-angle, l'altitude calculee est la source
autoritaire : si un ancien `facts_json.visibility_context` contient encore une
projection d'hemisphere contradictoire, le builder reconstruit
`horizon_position` et `source = "calculated_altitude"` depuis `altitude_deg`.
Les anciens faits persistants sans altitude finie, sans reference d'horizon
positive ou sans flag de visibilite ne sont plus reutilises : le runtime force
alors un nouveau calcul ephemeride complet au lieu de reconstruire un payload
enrichi depuis des faits obsoletes.

L'etape 3A.2 stabilisait alors le contrat en `natal_structured_v9`. Le schema
et le golden v9 sont dedies, et les artefacts v8 restent presents pour
historique. `chart_context.hemisphere_emphasis`
declare maintenant explicitement `count_scope = "mobile_chart_objects_only"`.
Le `visibility_context` des signaux de placement est recopie dans
`signals[].evidence.placement_context`, afin que la couche applicative n'ait
plus a recroiser les signaux avec `positions`. Les angles gardent un contexte
d'horizon, mais leur `is_visible` est `null` car un angle n'est pas visible
comme un corps astronomique. La secte et l'accent d'hemisphere servent
uniquement de contexte de ponderation, pas de section autonome.

L'etape 3D ajoute `lunar_phase_context` et fait passer le contrat a
`natal_structured_v12` quand les references lunaires sont injectees et le bloc
construit.

L'etape 3E ajoute `accidental_dignities`, enrichit
`positions[].accidental_dignity_context` et
`signals[].evidence.placement_context.accidental_dignity_context` pour les
signaux `object_position:*`, et fait passer le contrat courant a
`natal_structured_v13` lorsque les trois jeux de references (lunaire,
accidentel, secte) sont disponibles avec un `lunar_phase_context` construit.
Sans references accidentelles ou secte, le moteur reste en v12 sans bloc
accidentel.

L'etape 3G restructure **Limites connues** en decisions explicites
(`assumed_v13`, `llm_boundary`, `future_story`, `deprecated`) pour cadrer le
branchement LLM sans ambiguite sur les templates moteur.

L'etape 3F aligne les orbes de detection des aspects majeurs sur le referentiel
PostgreSQL : les cinq lignes `astral_aspects` de famille `major` portent
`default_orb_deg`, lues par `aspect_definitions()` et validees avant tout calcul
ephemeride (`validate_aspect_definitions` dans `runtime/references.rs`).
Contrairement a 3D (v12) ou 3E (v13), **3F ne cree pas de nouveau contrat JSON** :
`natal_structured_v13` reste le contrat courant. La detection geometrique
n'utilise plus `default_major_orb_deg` du profil produit ; ce champ reste charge
via `basic_payload_catalog` et n'est valide qu'en sanity check (positif, fini,
`<= astral_aspect_families.max_default_orb_deg` pour `major`), sans etre passe a
`EphemerisEngine::calculate_natal`. Seul
`aspect_min_strength` filtre ensuite les signaux `aspect:*` actifs.
Les **codes**, **angles** et **orbes** des aspects majeurs viennent de
`astral_aspects` (famille `major`). Le **nombre** attendu de majeurs est porte
par `astral_aspect_families.expected_aspect_count` (5 pour `major` dans le seed).
Le runtime ne duplique plus de liste de codes/angles en Rust : il valide
l'integrite des lignes chargees et compare leur effectif au referentiel famille.
Plafond d'orbe par famille `astral_aspect_families.max_default_orb_deg` (15° pour
`major` dans le seed) en validation et dans `canonical_aspect_orb_deg`.

`product_code = "basic"` reste volontairement conserve comme cle de routage
legacy pour les tables et les chemins runtime existants. Il ne decrit plus un
contrat produit minimal du moteur : le payload courant est un payload
moteur riche, route par `product_code = "basic"`, dont la profondeur
fonctionnelle est portee par `chart_context.payload_contract`, notamment
`calculation_scope`, `interpretation_scope` et `projection_depth`.

Le runtime conserve la chaine existante :

1. calcul des faits astrologiques ;
2. ecriture des positions, cuspides et aspects calcules ;
3. relecture des positions et aspects avec leur contexte de referentiel ;
4. aggregation des signaux ;
5. filtrage produit Basic ;
6. ecriture du payload canonique dans `astral_interpretation_generation_payloads`.

Cette etape prepare donc une entree propre, lisible, auditable et pre-orientee
editorialement.

## Etat de schema runtime

Le payload route basic depend directement du schema PostgreSQL materialise depuis
`json_db`. Apres les refactos de scoring, le runtime attend notamment :

- la table `astral_chart_object_signal_profiles`, source canonique des bases de
  priorite et des poids de source par objet calculable ;
- la colonne `astral_house_modalities.priority_delta`, source canonique du delta
  applique aux placements selon la modalite de maison ;
- la table `astral_interpretation_generated_outputs`, reservee aux sorties LLM
  localisees produites depuis un payload canonique ;
- la table `astral_accidental_dignity_condition_definitions`, source canonique
  des 15 codes de condition accidentelle MVP et de leurs `score_delta` ;
- la table `astral_object_sect_affinities`, source canonique des affinites de
  secte par objet pour le calcul `sect_affinity_*` ;
- la table `astral_lunar_phase_definitions`, source canonique des huit phases
  Soleil-Lune ;
- `astral_basic_product_scoring_profiles` : seuils d'emphase, limite de signaux
  actifs, `aspect_min_strength`, parametres d'axes de maisons (le champ
  `default_major_orb_deg` reste en base mais n'alimente plus la detection
  geometrique depuis 3F) ;
- `astral_aspects` : referentiel des aspects (`code`, `name`, `angle`, `family`,
  `default_orb_deg`) ; seuls les `family = 'major'` alimentent la detection ;
- `astral_aspect_families` : `expected_aspect_count` (5 pour `major`) et
  `max_default_orb_deg` (15° pour `major`) ;
- `astral_accidental_condition_triggers` : declencheurs MVP (modalite, mouvement,
  horizon, proximite angle, secte) ;
- `astral_accidental_scoring_params` et `astral_accidental_overall_polarity_bands` :
  baseline, orbe angle, paliers `overall_polarity` / `expression_quality` ;
- profil `astral_essential_dignity_score_weights` (deltas de priorite/poids
  signaux par type de dignite essentielle).

Le runtime charge ces references via `BasicPayloadCatalog` (`catalog.rs`) et
projette dans `chart_context` les snapshots `accidental_scoring` (baseline,
bornes min/max, orbe angle, bandes de polarite) et `product_scoring` pour la
validation de fraicheur (freshness) sans constantes en dur. Les payloads v13
sans ces snapshots ou avec des bandes non contigues sur `[0, 1]` sont rejetes.

Ces donnees ne doivent pas etre compensees par des valeurs applicatives en dur.
Si le binaire echoue avec une erreur SQL de relation ou de colonne manquante
(par exemple `column "default_orb_deg" does not exist` sur `astral_aspects`, ou
`column "expected_aspect_count" / "max_default_orb_deg" does not exist` sur
`astral_aspect_families`), la correction attendue est de resynchroniser PostgreSQL avec les fichiers
`json_db` via `scripts/import_json_db_to_postgres.py` ou le patch cible
`scripts/patch_astral_aspects_default_orb_deg.py` et
`scripts/patch_astral_aspect_families_expected_count.py`, pas de contourner la
lecture en Rust.

## Fichiers concernes

- `astral_calculator/src/features/natal/catalog.rs` : re-export canonique de
  `BasicPayloadCatalog` et des validateurs associes ; aucun fixture builder de
  test n'y vit plus.
- `tests/common/natal_catalog.rs` : fixture `test_catalog()` reservee aux tests
  racine ; les builders production recoivent maintenant un
  `BasicPayloadCatalog` explicite au lieu d'un fallback implicite.
- `astral_calculator/src/domain.rs` : structures runtime et payload JSON.
- `astral_calculator/src/facts.rs` : helpers de libelles signe/maison.
- `astral_calculator/src/ephemeris.rs` : enrichissement des positions calculees.
- `astral_calculator/src/aspects.rs` : detection geometrique des aspects
  majeurs (`canonical_aspect_orb_deg`, `detect_aspects`) et calcul de l'orbe
  observe, de la phase et de la force brute.
- `astral_calculator/src/dignities.rs` : detection MVP des dignites essentielles majeures.
- `astral_calculator/src/features/payload/accidental_dignities.rs` : evaluation MVP
  des dignites accidentelles et projection vers positions, signaux et dominantes.
- `astral_calculator/src/features/payload/lunar_phase.rs` : construction de
  `lunar_phase_context` depuis les references lunaires.
- `astral_calculator/src/features/signals/` : construction, filtrage et
  priorisation des signaux du payload route basic.
- `astral_calculator/src/features/payload/` : assemblage du payload final et de
  ses blocs contractuels.
- `astral_calculator/src/infra/db/runtime_repository.rs` : persistance, relecture des
  positions et enrichissement SQL depuis les referentiels de signes, maisons,
  objets, angles et aspects.
- `astral_calculator/src/runtime/` : orchestration runtime,
  validation des references (`validate_aspect_definitions`,
  `major_aspect_family_reference` dans `infra/db/runtime_repository.rs`) et regeneration des
  anciens payloads.
- `astral_calculator/src/application/natal_runtime_service.rs` : `calculate_natal_basic`
  (chargement `aspect_definitions`, validation, puis calcul ephemeride).
- `json_db/astral_accidental_dignity_condition_definitions.json` : definitions
  canoniques des 15 conditions accidentelles MVP.
- `json_db/astral_object_sect_affinities.json` : affinites de secte par objet.
- `json_db/astral_lunar_phase_definitions.json` : definitions des phases lunaires.
- `json_db/astral_aspects.json` : referentiel des aspects (codes, angles, orbes).
- `json_db/astral_aspect_families.json` : familles d'aspects,
  `expected_aspect_count` et `max_default_orb_deg`.
- `astral_calculator/src/infra/db/models.rs` : `AspectDefinition` (avec
  `max_default_orb_deg` issu du JOIN famille) et `MajorAspectFamilyReference`.
- `scripts/patch_astral_aspects_default_orb_deg.py` : colonne et orbes
  `astral_aspects.default_orb_deg`, coherence effectif / famille.
- `scripts/psql_docker.py` : execution SQL via `docker compose exec` (fallback `psql` local).
- `scripts/patch_astral_aspect_families_expected_count.py` : colonnes
  `expected_aspect_count` et `max_default_orb_deg` sur `astral_aspect_families`.
- `tests/aspects_tests.rs` : non-regression geometrie, axes structurels et orbes
  par aspect.
- `tests/common/json_db.rs` : fixtures de test chargees depuis
  `json_db/astral_aspects.json` (`include_str!`) pour eviter la derive entre seed
  et tests.
- `tests/runtime_tests.rs` : validation referentiel aspects (`validate_aspect_definitions_*`).
- `contracts/calculator/natal_structured_v13.schema.json` :
  schema JSON du contrat courant `natal_structured_v13`.
- Les schemas historiques v8 a v12 ont ete retires du depot lors de la
  centralisation des contrats calculateur sous `contracts/calculator`.
- `tests/golden/basic_payload_v8_paris_1990.json` : fixture golden historique
  du contrat Basic v8.
- `tests/golden/natal_payload_v9_paris_1990.json` : fixture golden du contrat
  historique v9.
- `tests/golden/natal_payload_v10_paris_1990.json` : fixture golden historique
  du contrat v10.
- `tests/golden/natal_payload_v11_paris_1990.json` : fixture golden historique
  du contrat v11.
- `tests/golden/natal_payload_v12_paris_1990.json` : fixture golden historique
  du contrat v12.
- `tests/golden/natal_payload_v13_paris_1990.json` : fixture golden du contrat
  courant v13 (`chart_calculation_id: 27`).
- `tests/contract_basic_v8_tests.rs` : validation schema, golden et invariants
  metier non negociables pour le contrat courant v13.
- `scripts/verify_basic_v8_golden.ps1`, `scripts/verify_natal_v9_golden.ps1`,
  `scripts/verify_natal_v10_golden.ps1`, `scripts/verify_natal_v11_golden.ps1`
  et `scripts/verify_natal_v12_golden.ps1` : comparaisons historiques de
  projection golden, sans validation JSON Schema depuis le retrait des schemas
  v8 a v12.
- `scripts/verify_natal_v13_golden.ps1` : verification CI/local de projection
  stable v13 apres regeneration du payload par le moteur (`signal_keys` triees
  avant diff).

## Contrat des positions

Chaque position expose maintenant les champs lisibles en plus des IDs :

```json
{
  "object_code": "sun",
  "object_name": "Sun",
  "longitude_deg": 84.8759,
  "sign_id": 3,
  "sign_code": "gemini",
  "sign_name": "Gemini",
  "house_id": 9,
  "house_number": 9,
  "house_name": "Beliefs",
  "motion_state_id": 1,
  "sign_context": {
    "element": "air",
    "element_label": "Air",
    "modality": "mutable",
    "modality_label": "Mutable",
    "polarity": "yang",
    "polarity_label": "Yang",
    "keywords": ["communication", "curiosity"]
  },
  "house_context": {
    "theme_code": "beliefs"
  },
  "house_modality": {
    "code": "cadent",
    "label": "Cadent",
    "accidental_strength": "weak_or_background",
    "interpretation_weight": "lower_for_external_manifestation"
  },
  "object_context": {
    "role": "luminary",
    "role_label": "Luminary",
    "nature": ["luminary"],
    "is_luminary": true,
    "is_planet_symbolic": false,
    "is_visible_to_naked_eye": true
  },
  "motion_context": {
    "motion_state": "direct",
    "label": "Direct",
    "motion_family": "forward"
  },
  "dignity_context": [
    {
      "fact_type": "essential_dignity",
      "dignity_type": "domicile",
      "dignity_label": "Domicile",
      "polarity": "dignity",
      "strength_score": 1.0
    }
  ],
  "visibility_context": {
    "horizon_position_id": 1,
    "horizon_position": "above_horizon",
    "altitude_deg": 12.5,
    "is_visible": true,
    "source": "calculated_altitude"
  }
}
```

Les IDs restent presents pour l'audit et les relations DB. Les libelles viennent :

- des referentiels `astral_signs`, `astral_sign_profiles`,
  `astral_sign_keywords`, `astral_houses`, `astral_house_modalities`,
  `astral_chart_object_definitions`, `astral_object_nature_assignments`,
  `astral_object_motion_states` et `astral_angle_points` charges avant le
  calcul pour les nouveaux faits ;
- des joins equivalents quand un payload est reconstruit depuis la DB.

`house_context.theme_code` vient de `astral_houses.theme_code`. Le runtime ne
derive pas ce code depuis le nom de maison, car certains cas ne sont pas
mecaniques (`Self` -> `identity`, `Health` -> `work_health`,
`Transformation` -> `shared_resources`, `Subconscious` -> `inner_world`).

Le calcul geometrique conserve seulement les operations derivees de la
longitude : slot zodiacal et numero de maison. Les IDs, codes et noms de signes
ou de maisons sont resolus depuis les tables. Le runtime refuse de calculer si
les 12 signes ou les 12 maisons ne sont pas presents ou si les references sont
ambigues. Depuis la stabilisation v9, le contrat refuse aussi de reutiliser un
payload existant si les contextes de placement utiles sont absents ou
incomplets.

Depuis 2B.1, `dignity_context` est toujours expose comme tableau. Il vaut `[]`
quand l'objet ne recoit aucune dignite essentielle majeure reconnue par le MVP.
Cette convention evite les `null` dans le contrat JSON et couvre les placements
qui peuvent cumuler deux dignites classiques, par exemple Mercure en Vierge
(`domicile` et `exaltation`) ou Mercure en Poissons (`detriment` et `fall`).

## Contrat des angles 2E

Le payload expose les quatre angles principaux dans un tableau top-level
`angles`. Ces faits sont aussi presents dans `positions`, mais `angles` donne un
acces direct au triptyque Basic et aux axes :

```json
{
  "angle_code": "ascendant",
  "angle_name": "Ascendant",
  "axis": "horizontal",
  "opposite_angle_code": "descendant",
  "longitude_deg": 155.4787,
  "sign_id": 6,
  "sign_code": "virgo",
  "sign_name": "Virgo",
  "house_id": 1,
  "house_number": 1,
  "house_name": "Self"
}
```

Les longitudes de l'Ascendant et du MC viennent de `swiss_eph::safe::houses`.
Le Descendant et l'IC sont derives par opposition exacte a 180 degres. Les
metadonnees non geometriques (`axis`, code oppose, maison associee, libelles,
description, ordre de tri) viennent de `astral_angle_points` et des objets
calculables actifs de `astral_chart_objects`. La table de reference utilise des
codes courts (`asc`, `dsc`, `mc`, `ic`) dans `angle_context`, mais le tableau
top-level `angles` expose `opposite_angle_code` sous forme de code objet long
quand le correspondant est present dans les positions (`ascendant`,
`descendant`, `mc`, `ic`). Cette resolution est faite depuis les positions
relues, pas depuis un mapping code en dur.

Les signaux d'angle utilisent la forme stable `angle:<angle_code>:sign:<sign>`,
par exemple `angle:ascendant:sign:virgo`. L'Ascendant est place dans
`core_identity` avec le Soleil et la Lune. Le MC peut alimenter
`background_factors` comme contexte de vocation, visibilite ou direction
publique. Depuis la stabilisation v9, `signals[].evidence.opposite_angle_code`
conserve le code court issu du referentiel (`dsc`, `asc`, `ic`, `mc`) et
`signals[].evidence.opposite_angle_object_code` expose le code objet long
homogene avec `angles[].opposite_angle_code`.

Les oppositions Ascendant-Descendant et MC-IC restent des axes structurels. Elles
ne doivent pas produire de signal actif `aspect:*`, ne doivent pas alimenter
`main_tension_or_support`, et ne doivent pas ajouter la raison
`strong_aspect_participant` a `chart_emphasis.dominant_objects`. Le runtime les
reconnait soit au moment de la detection geometrique via
`angle_context.angle_point_code`, `opposite_angle_code` et `axis`, soit au moment
de l'assemblage/validation du payload via les paires d'angles qui partagent le
meme `axis`.

Pour eviter qu'un ancien calcul `completed` soit recycle sans angles, le runtime
verifie que les positions persistantes contiennent tous les objets d'angle
attendus par `astral_angle_points`. Si ce n'est pas le cas, il cree un nouvel
`execution_attempt` au lieu de reconstruire un payload incomplet.

## Contrat des signaux

Les signaux actifs du payload route basic sont limites a 12.

Un signal de position contient un titre lisible, des champs semantiques et les
preuves techniques dans `evidence` :

```json
{
  "signal_key": "object_position:sun",
  "theme_code": "beliefs",
  "title": "Sun in Gemini, house 9",
  "summary": "Sun is placed in Gemini and the Beliefs house, emphasizing this chart factor through a concrete, readable placement.",
  "priority_score": 100.0,
  "confidence_score": 0.95,
  "interpretive_hint": "Sun expresses through Gemini qualities in the field of Beliefs.",
  "semantic_tags": [
    "placement",
    "sun",
    "gemini",
    "learning",
    "adaptability",
    "house_9",
    "beliefs",
    "philosophy",
    "travel"
  ],
  "source_weight": 1.0,
  "aggregation_group": "gemini:house_9",
  "aspect_context": null,
  "evidence": {
    "fact_type": "object_position",
    "chart_object_id": 1,
    "object_code": "sun",
    "object_name": "Sun",
    "sign_id": 3,
    "sign_code": "gemini",
    "sign_name": "Gemini",
    "house_id": 9,
    "house_number": 9,
    "house_name": "Beliefs",
    "longitude_deg": 84.8759,
    "placement_context": {
      "sign_context": {
        "element": "air",
        "modality": "mutable",
        "polarity": "yang",
        "keywords": ["communication", "curiosity"]
      },
      "house_context": {
        "theme_code": "beliefs"
      },
      "house_modality": {
        "code": "cadent",
        "accidental_strength": "weak_or_background",
        "interpretation_weight": "lower_for_external_manifestation"
      },
      "object_context": {
        "role": "luminary",
        "nature": ["luminary"],
        "is_luminary": true
      },
      "motion_context": {
        "motion_state": "direct",
        "label": "Direct",
        "motion_family": "forward"
      },
      "dignity_context": [],
      "visibility_context": {
        "horizon_position_id": 1,
        "horizon_position": "above_horizon",
        "altitude_deg": 12.5,
        "is_visible": true,
        "source": "calculated_altitude"
      }
    },
    "essential_dignities": []
  }
}
```

Un signal d'aspect utilise les codes stables dans `signal_key`, mais pas dans le
texte utilisateur :

```json
{
  "signal_key": "aspect:sun:mercury:conjunction",
  "theme_code": "aspect",
  "title": "Sun conjunction Mercury",
  "summary": "Sun and Mercury form a conjunction with 1.01 degrees of orb; the phase is separating.",
  "priority_score": 69.92,
  "confidence_score": 0.85,
  "interpretive_hint": "Read this conjunction as an amplifying contact between Sun and Mercury, with attention to the separating phase.",
  "semantic_tags": [
    "aspect",
    "conjunction",
    "major",
    "intensification",
    "amplifying",
    "high_strength"
  ],
  "source_weight": 1.75,
  "aggregation_group": "aspect:conjunction",
  "aspect_context": {
    "aspect_family": "major",
    "primary_valence": null,
    "intensity_modifier": "amplifying",
    "secondary_effect": null,
    "dynamic_quality": "intensification",
    "phase_state": "separating",
    "valence_family": "intensity",
    "is_tonal_valence": false,
    "is_intensity_modifier": true
  },
  "evidence": {
    "fact_type": "aspect",
    "source_chart_object_id": 1,
    "source_object_code": "sun",
    "source_object_name": "Sun",
    "target_chart_object_id": 3,
    "target_object_code": "mercury",
    "target_object_name": "Mercury",
    "aspect_id": 1,
    "aspect_code": "conjunction",
    "aspect_name": "Conjunction",
    "aspect_family": "major",
    "orb_deg": 1.0084,
    "phase_state": "separating",
    "is_applying": false,
    "is_exact": false,
    "strength_score": 0.874,
    "calculation_notes": {
      "aspect_code": "conjunction",
      "aspect_name": "Conjunction",
      "exact_angle_deg": 0.0,
      "orb_limit_deg": 8.0,
      "separation_deg": 1.0084
    }
  }
}
```

### Champs semantiques 1B

Les champs ajoutes par l'etape 1B sont :

- `theme_code` : theme editorial principal du signal. Pour les placements et
  angles, il vient de `astral_houses.theme_code` via `house_context`; pour les
  aspects, dignites ou autres familles, il vient de la famille de signal.
- `summary` : phrase templatee de synthese moteur sur le signal ; aide
  structuree, pas texte final utilisateur (voir `llm_boundary`, section Limites connues).
- `interpretive_hint` : indice court derive du contexte (placement, aspect, dignite).
  Aide moteur structuree, pas prose finale ; pour les aspects, integre la valence 2C
  via `aspect_context`.
- `semantic_tags` : tags stables utiles pour grouper, filtrer ou guider la
  redaction.
- `source_weight` : poids relatif de la source astrologique. Il est fourni par
  `astral_chart_object_signal_profiles.source_weight` via
  `object_context.signal_scoring`.
- `aggregation_group` : cle de regroupement editoriale.

Ces champs sont stockes dans `astral_interpretation_signals.payload_json`, puis
remontes dans le payload final par `payload.rs`.

`aspect_context` est egalement expose au niveau de chaque `BasicSignal`. Il
contient un objet structure uniquement pour les signaux `aspect:*` ; pour les
placements, dignites et clusters, il est serialise a `null`.

### Champs contextuels 2A

Les champs ajoutes par l'etape 2A sont volontairement limites aux preuves utiles
pour le calcul et la redaction. Ils ne recopient pas les faits runtime bruts,
mais ils peuvent embarquer un referentiel semantique complet quand ce
referentiel est directement exploitable par une couche applicative externe.

- `sign_context` : element, modalite zodiacale, polarite et liste complete des
  mots-cles principaux du signe depuis `astral_sign_keywords.keywords_json`.
- `house_context` : contexte editorial canonique de maison, dont
  `theme_code`, depuis `astral_houses.theme_code`.
- `house_modality` : modalite de maison, force accidentelle, delta de priorite
  et poids d'interpretation.
- `object_context` : role astrologique, nature principale et indicateurs de
  visibilite/symbolique. Il inclut aussi `signal_scoring`, issu de
  `astral_chart_object_signal_profiles`, avec `position_priority_base`,
  `angle_priority_base` et `source_weight`.
- `motion_context` : etat de mouvement lisible, libelle et famille de mouvement.

Dans `positions`, ces contextes sont exposes directement comme preuves
structurees. Dans les signaux de placement, ils sont imbriques dans
`evidence.placement_context`, afin de rester associes au fait astrologique et de
ne pas creer un bloc redactionnel autonome.

La liste `sign_context.keywords` reste volontairement non tronquee. Elle
represente le vocabulaire semantique disponible pour le signe, pas une liste de
points a rediger un par un. Ces mots-cles servent a guider la synthese externe,
a eviter l'invention et a permettre une lecture plus riche sans exposer les
preuves brutes comme une section autonome.

Les tags semantiques des placements integrent aussi les codes utiles comme
`air`, `mutable`, `yang`, `cadent`, `luminary` ou `direct`. La priorite d'un
placement est calculee a partir de donnees canoniques : base de priorite issue
de `astral_chart_object_signal_profiles.position_priority_base`, delta de
modalite issu de `astral_house_modalities.priority_delta`, puis delta de
dignite borne. Les angles utilisent `angle_priority_base` quand il est defini.

### Validation des profils de scoring

Les valeurs de scoring ne sont pas des fallbacks applicatifs. Elles font partie
du referentiel canonique charge depuis la base :

- chaque objet actif et calculable doit avoir une ligne
  `astral_chart_object_signal_profiles` pour la `reference_version_id` du
  calcul ;
- `position_priority_base` doit etre present et compris entre `0` et `100` ;
- `source_weight` doit etre present et positif ou nul ;
- les objets dont le role astrologique est `angle` doivent aussi avoir
  `angle_priority_base` entre `0` et `100` ;
- chaque maison doit exposer une modalite avec
  `astral_house_modalities.priority_delta`.

Le runtime valide ces preconditions avant le calcul. Si une valeur manque, il
renvoie une erreur de reference au lieu de produire un `priority_score` ou un
`source_weight` sous-pondere par defaut. Les fonctions de scoring Rust restent
pures et lisent uniquement `object_context.signal_scoring` et
`house_modality.priority_delta`; elles ne redefinissent pas de mapping par
`object_code`.

Point de vigilance operationnel : une base deja creee avant l'ajout de ces
referentiels peut contenir les anciennes tables mais manquer
`astral_chart_object_signal_profiles`, `astral_interpretation_generated_outputs`,
`astral_house_modalities.priority_delta`, `astral_aspects.default_orb_deg`, ou
les metadonnees `astral_aspect_families.expected_aspect_count` /
`astral_aspect_families.max_default_orb_deg`.
Dans ce cas, le programme ne doit pas demarrer avec des fallbacks. Il faut
appliquer les ajouts issus de `json_db`, executer
`scripts/patch_astral_aspect_families_expected_count.py` puis
`scripts/patch_astral_aspects_default_orb_deg.py` (metadonnees famille + orbes
par aspect + verification que le nombre de majeurs correspond a
`expected_aspect_count` et que chaque orbe respecte `max_default_orb_deg`),
ou relancer l'import PostgreSQL complet si la conservation des donnees runtime
n'est pas requise.

### Champs de dignite 2B

Les champs ajoutes par l'etape 2B sont :

- `dignities` : liste top-level des dignites essentielles detectees dans le
  theme, avec objet, signe, type de dignite, polarite, score et eventuel
  `signal_key` actif associe.
- `positions[].dignity_context` : preuve courte de dignite pour la position,
  exposee comme tableau quand plusieurs dignites s'appliquent.
- `signals[].evidence.essential_dignities` : tableau de preuves de dignite
  rattache a un signal de placement.
- `dignity:*` : signaux autonomes produits seulement pour les dignites majeures
  significatives.

Exemple top-level :

```json
{
  "dignities": [
    {
      "object_code": "saturn",
      "object_name": "Saturn",
      "sign_id": 10,
      "sign_code": "capricorn",
      "sign_name": "Capricorn",
      "dignity_type": "domicile",
      "dignity_label": "Domicile",
      "polarity": "dignity",
      "strength_score": 1.0,
      "signal_key": "dignity:saturn:domicile:capricorn"
    }
  ]
}
```

Exemple de signal de dignite :

```json
{
  "signal_key": "dignity:saturn:domicile:capricorn",
  "theme_code": "functional_strength",
  "title": "Saturn strongly placed in Capricorn",
  "summary": "Saturn is in Capricorn, a sign where its function is reinforced by domicile.",
  "priority_score": 88.0,
  "confidence_score": 0.95,
  "interpretive_hint": "Treat Saturn in Capricorn as a domicile modifier for the existing placement signal.",
  "semantic_tags": [
    "dignity",
    "saturn",
    "capricorn",
    "domicile",
    "functional_strength",
    "structure",
    "responsibility"
  ],
  "source_weight": 0.75,
  "aggregation_group": "dignity:saturn",
  "aspect_context": null,
  "evidence": {
    "fact_type": "essential_dignity",
    "chart_object": "saturn",
    "sign_code": "capricorn",
    "dignity_type": "domicile",
    "polarity": "dignity",
    "strength_score": 1.0,
    "is_major": true
  }
}
```

Les dignites modifient les placements de facon moderee :

- le `priority_score` d'un placement recoit un delta borne a `+9.0` meme si
  plusieurs dignites s'appliquent ;
- le `source_weight` d'un placement recoit un delta borne a `+0.2` ;
- les signaux `dignity:*` ont leur propre `priority_score`, mais restent soumis
  au filtrage du payload route basic de 12 signaux actifs ;
- les dignites actives liees a un objet selectionne dans `reading_plan` sont
  ajoutees aux sources du slot, y compris quand le placement de l'objet a ete
  fusionne dans un cluster ;
- dans les slots qui limitent un nombre d'objets, comme `expression_style` ou
  `background_factors`, les dignites associees ne consomment pas le quota
  d'objets. Elles accompagnent l'objet selectionne au lieu de remplacer un autre
  placement attendu ;
- un meme signal n'est assigne qu'une fois par defaut. S'il est candidat a un
  second slot sans role distinct, il reste dans son slot primaire et remonte
  seulement dans `secondary_slot_candidates` pour audit.

Le MVP couvre les dignites essentielles majeures par signe :

- `domicile` ;
- `exaltation` ;
- `detriment` ;
- `fall`.

Il ne couvre pas encore les dignites mineures par triplicite, terme ou face.

### Champs d'aspect 2C

Les champs ajoutes par l'etape 2C sont :

- `signals[].aspect_context` : contexte interpretatif structure pour chaque
  signal `aspect:*` ; il vaut `null` pour les autres familles de signaux.
- `aspect_context.aspect_family` : famille issue de `astral_aspects.family`.
- `aspect_context.primary_valence` : valence principale issue des effets
  `primary_valence` de `astral_aspect_interpretive_effects`.
- `aspect_context.intensity_modifier` : modificateur d'intensite issu des
  effets `intensity_modifier`, par exemple `amplifying`.
- `aspect_context.secondary_effect` : effet secondaire eventuel issu des effets
  `secondary_effect`.
- `aspect_context.dynamic_quality` : qualite redactionnelle derivee de la
  valence ou du modificateur (`flow`, `tension`, `adjustment`,
  `intensification`, `symbolic`, `integration`, `contextual`).
- `aspect_context.valence_family`, `is_tonal_valence` et
  `is_intensity_modifier` : famille et flags issus de
  `astral_interpretive_valence` pour l'effet effectivement expose. Quand un
  aspect n'a pas de valence principale mais a un modificateur, comme la
  conjonction avec `amplifying`, ces champs decrivent le modificateur.
- `signals[].interpretive_hint` pour les aspects : phrase courte derivee de
  `primary_valence`, `intensity_modifier` ou `dynamic_quality`, sans exposer les
  cles techniques au lecteur final. Quand une valence principale et un
  modificateur sont presents ensemble, le hint exprime les deux sans traiter le
  modificateur comme une valence autonome.

Le runtime ne lit pas une colonne texte libre sur `astral_aspect_profiles` pour
decider la valence. Il passe par :

1. `astral_aspect_profiles.aspect_id` ;
2. `astral_aspect_interpretive_effects.aspect_profile_id` ;
3. `astral_interpretive_valence.id`.

Les roles d'effet sont contractuels. `primary_valence` peut guider le ton
principal d'un aspect ; `intensity_modifier` augmente ou focalise l'intensite,
mais ne decide pas seul si l'aspect est facilitant ou tendu. Ainsi une
conjonction expose `intensity_modifier = "amplifying"` et
`primary_valence = null`.

Les tags semantiques des aspects reprennent cette couche interpretative. Une
conjonction forte peut par exemple produire :

```json
[
  "aspect",
  "conjunction",
  "major",
  "intensification",
  "amplifying",
  "high_strength"
]
```

Un sextile ou trigone ajoute typiquement `flow` et une valence comme
`supportive` ou `harmonious`. Un carre ou une opposition ajoute typiquement
`tension` et une valence comme `dynamic_challenging` ou `polarizing`.

### Synthese de dominance 2D

Le payload expose maintenant `chart_emphasis`, calcule cote code avant toute
synthese externe. Cette couche resume la hierarchie globale du theme pour eviter
de deduire les dominantes depuis les signaux bruts :

```json
{
  "chart_emphasis": {
    "dominant_signs": [
      {
        "sign_code": "capricorn",
        "score": 0.87,
        "reasons": [
          "sun_in_sign",
          "saturn_domicile",
          "sign_house_cluster",
          "multiple_objects"
        ]
      }
    ],
    "dominant_houses": [
      {
        "house_number": 2,
        "theme_code": "resources",
        "score": 0.87,
        "reasons": [
          "sun_in_house",
          "cluster",
          "saturn_domicile"
        ]
      }
    ],
    "dominant_objects": [
      {
        "object_code": "saturn",
        "score": 0.78,
        "reasons": [
          "domicile",
          "cluster_participant",
          "capricorn_emphasis",
          "strong_aspect_participant"
        ]
      }
    ]
  }
}
```

Les scores sont normalises dans chaque famille entre `0` et `1` contre une
echelle fixe, pas contre le meilleur element du theme. Un score de `1.0`
signifie donc une saturation forte de la famille concernee, pas simplement le
rang 1 local. Les raisons sont
des cles auditables issues des placements (`sun_in_sign`, `sun_in_house`), des
concentrations (`multiple_objects`, `sign_house_cluster`, `cluster`), des
dignites (`saturn_domicile`, `domicile`), de la dominante de signe reportee sur
les objets (`capricorn_emphasis`) et des aspects actifs forts
(`strong_aspect_participant`).

Le filtrage garde le resume au niveau "dominance" plutot qu'au niveau simple
classement :

- `dominant_signs` et `dominant_houses` ne gardent que les scores `>= 0.35`,
  sauf fallback vers le meilleur item quand aucun score ne franchit ce seuil ;
- `dominant_objects` ne garde que les scores `>= 0.50` qui ont au moins une
  raison autre que `placement`, sauf fallback vers le meilleur objet quand aucun
  objet ne franchit ce seuil ;
- les listes sont triees par score decroissant et tronquees a 3 signes,
  3 maisons et 5 objets ;
- un objet present uniquement parce qu'il est un luminaire ou une planete
  importante de base ne doit pas etre presente comme dominant si aucun autre
  indice ne le soutient ;
- les raisons comme `gemini_emphasis` ou `capricorn_emphasis` ne sont ajoutees
  aux objets que si le signe concerne franchit lui-meme le seuil de dominance.

Exemple reel genere avec les valeurs de verification Paris / 2024-06-15 :

```json
{
  "chart_emphasis": {
    "dominant_signs": [
      {
        "sign_code": "gemini",
        "score": 1.0,
        "reasons": [
          "sun_in_sign",
          "mercury_in_sign",
          "venus_in_sign",
          "jupiter_in_sign",
          "multiple_objects",
          "mercury_domicile",
          "jupiter_detriment",
          "sign_house_cluster"
        ]
      }
    ],
    "dominant_houses": [
      {
        "house_number": 9,
        "theme_code": "beliefs",
        "score": 1.0,
        "reasons": [
          "sun_in_house",
          "mercury_in_house",
          "jupiter_in_house",
          "uranus_in_house",
          "multiple_objects",
          "mercury_domicile",
          "jupiter_detriment",
          "cluster"
        ]
      }
    ],
    "dominant_objects": [
      {
        "object_code": "mercury",
        "score": 0.8566,
        "reasons": [
          "placement",
          "domicile",
          "cluster_participant",
          "strong_aspect_participant",
          "gemini_emphasis"
        ]
      }
    ]
  }
}
```

L'etape 2D.1 est historique dans le payload moteur courant : les dominantes ne
sont plus projetees dans un plan de redaction. `chart_emphasis` reste un bloc
top-level de ponderation et d'audit. Une couche LLM externe peut l'utiliser
comme contexte, mais le runtime Rust ne produit pas de references de section ni
de consignes de redaction associees.

## Signaux agreges du payload route basic

L'etape 1B ajoute un premier type de signal agrege :

```json
{
  "signal_key": "cluster:capricorn:house_2",
  "theme_code": "resources",
  "title": "Strong concentration in Capricorn, house 2",
  "summary": "4 chart factors are concentrated in Capricorn and the Resources house, giving extra interpretive weight to this area of the chart.",
  "priority_score": 99.0,
  "confidence_score": 0.9,
  "interpretive_hint": "Read this as a repeated emphasis: Capricorn qualities are focused through the themes of the Resources house.",
  "semantic_tags": [
    "cluster",
    "capricorn",
    "house_2",
    "resources",
    "structure",
    "responsibility",
    "security",
    "value"
  ],
  "source_weight": 2.3,
  "aggregation_group": "capricorn_house_2_cluster",
  "aspect_context": null,
  "evidence": {
    "fact_type": "position_cluster",
    "cluster_type": "sign_house",
    "sign_code": "capricorn",
    "sign_name": "Capricorn",
    "house_number": 2,
    "house_name": "Resources",
    "source_signals": [
      "object_position:sun",
      "object_position:saturn",
      "object_position:neptune",
      "object_position:uranus"
    ],
    "source_objects": [
      "sun",
      "saturn",
      "neptune",
      "uranus"
    ]
  }
}
```

Un cluster `sign_house` est produit quand au moins trois objets sont places dans
le meme couple `(sign_code, house_number)`. Il entre dans le meme filtrage du
payload route basic que les autres signaux et compte donc dans la limite des 12
signaux actifs.

## Filtrage du payload route basic

Le filtrage est applique dans `signals.rs` :

- les signaux sont tries par `priority_score` decroissant ;
- les aspects dont `strength_score < 0.4` passent en `suppressed` ;
- les aspects angle-angle passent aussi en `suppressed` des l'agregation, sauf
  les axes structurels Ascendant-Descendant et MC-IC qui ne creent pas de signal
  actif du tout ;
- les signaux `dignity:*` sont ajoutes avant le tri final quand la dignite est
  majeure et suffisamment significative ;
- les clusters semantiques sont ajoutes avant le tri final ;
- les sources secondaires d'un cluster retenu actif passent en `merged`, sauf
  Soleil, Lune, Ascendant et MC qui restent actifs comme marqueurs centraux ;
- quand des fusions liberent des places dans les 12 signaux du payload route
  basic, le runtime
  remonte les prochains signaux eligibles sans reactiver les aspects faibles ;
- si aucun aspect de tension fort n'est actif apres le filtrage initial alors
  qu'un carre ou une opposition atteint `strength_score >= 0.75`, le runtime
  remplace le signal actif non essentiel le moins prioritaire par la meilleure
  tension forte disponible. Cette protection de filtrage reste volontairement
  geometrique afin de ne pas perdre les tensions majeures classiques, mais les
  axes structurels d'angles et les aspects angle-angle ne sont pas eligibles a
  cette preservation ;
- si aucun aspect fort planete-planete ou planete-angle n'est actif apres cette
  premiere preservation, mais qu'un tel aspect atteint `strength_score >= 0.75`,
  le runtime preserve le meilleur aspect fort disponible afin de garder une
  dynamique de lecture exploitable ;
- seuls les signaux actifs relus depuis la DB restent eligibles au payload ;
- `payload.rs` filtre encore les anciens aspects d'axe structurel non marques et
  les anciens aspects angle-angle actifs quand les positions d'angle definissent
  ces objets, puis tronque le resultat final a 12 signaux comme garde de lecture.

Les signaux supprimes restent persistables dans `astral_interpretation_signals`
avec `suppression_state = 'suppressed'`, mais ne remontent pas dans le payload
route basic final.

Les signaux `merged` sont egalement persistables dans
`astral_interpretation_signals`, mais ils ne remontent pas dans le payload final
car les requetes de lecture ne selectionnent que `suppression_state = 'active'`.
Ils conservent une trace `editorial_state` dans `payload_json` avec la cle du
cluster qui les represente.

Apres une evolution du format des cles ou du filtrage, la table peut conserver
d'anciens signaux en `suppressed`, par exemple d'anciens aspects avec des cles
techniques historiques. Ils restent utiles pour l'audit, mais ne sont pas
consideres par le payload final tant que leur `suppression_state` n'est pas
`active`.

Si un ancien signal d'axe structurel est encore actif, par exemple
`aspect:ascendant:descendant:opposition`, le payload final le retire quand les
positions contiennent deux angles du meme `axis`. Le validateur runtime refuse
aussi de reutiliser un payload persiste qui contient encore un tel signal.

## Plan de lecture moteur route basic

`reading_plan` ordonne les signaux actifs par slots editoriaux (`core_identity`,
`dominant_cluster`, `main_tension_or_support`, etc.). C'est un **plan de lecture
moteur**, pas un plan redactionnel obligatoire pour le LLM (etiquette `llm_boundary`,
section Limites connues).

Le payload final contient maintenant `reading_plan` :

```json
{
  "reading_plan": [
    {
      "slot": "core_identity",
      "title": "Core identity markers",
      "source_signal_keys": [
        "object_position:sun",
        "object_position:moon"
      ],
      "primary_signal_keys": [
        "object_position:sun",
        "object_position:moon"
      ],
      "secondary_slot_candidates": []
    },
    {
      "slot": "dominant_cluster",
      "title": "Dominant repeated theme",
      "source_signal_keys": [
        "cluster:capricorn:house_2",
        "dignity:saturn:domicile:capricorn"
      ],
      "primary_signal_keys": [
        "cluster:capricorn:house_2",
        "dignity:saturn:domicile:capricorn"
      ],
      "secondary_slot_candidates": [
        {
          "signal_key": "object_position:sun",
          "primary_slot": "core_identity",
          "candidate_slot": "dominant_cluster"
        }
      ]
    },
    {
      "slot": "main_tension_or_support",
      "title": "Main dynamic aspect",
      "source_signal_keys": [
        "aspect:moon:neptune:sextile",
        "aspect:sun:moon:sextile",
        "aspect:jupiter:uranus:opposition"
      ],
      "primary_signal_keys": [
        "aspect:moon:neptune:sextile",
        "aspect:sun:moon:sextile",
        "aspect:jupiter:uranus:opposition"
      ],
      "secondary_slot_candidates": []
    }
  ]
}
```

Le plan est construit dans `payload.rs` a partir des signaux actifs. Il reste
dans le moteur, mais il n'est pas une consigne LLM : c'est seulement une
structure de regroupement et de priorisation des signaux. Il indique quels
signaux sont centraux, quels signaux sont secondaires et quels regroupements
servent l'audit du payload. La couche LLM externe peut s'en servir comme entree,
mais elle porte seule les objectifs de redaction, la langue cible, le ton et les
regles d'evitement.

Les slots suivants sont produits quand les sources correspondantes existent :

- `core_identity` : Soleil, Lune, Ascendant ;
- `dominant_cluster` : premier cluster actif, sources candidates associees et
  dignites actives des objets sources, puis resolution editoriale des doublons ;
- `main_tension_or_support` : jusqu'a trois aspects actifs prioritaires,
  reequilibres avec `aspect_context` pour conserver au moins un appui ou une
  tension quand ces dynamiques existent dans les aspects actifs ; les axes
  structurels d'angles et les autres aspects angle-angle en sont exclus ;
- `expression_style` : Mercure, Venus, Mars, avec leurs dignites actives si
  elles sont presentes ;
- `background_factors` : MC, Jupiter, Saturne, Uranus, Neptune, Pluton si
  encore actifs, avec leurs dignites actives si elles sont presentes.

Chaque item expose `source_signal_keys` et `primary_signal_keys`. Aujourd'hui,
ces deux listes sont identiques apres resolution editoriale ; `primary_signal_keys`
rend explicite que ces signaux sont les sources principales du slot. Quand un
signal etait candidat a un slot ulterieur mais a deja ete assigne, le slot
ulterieur ne le repete pas dans `source_signal_keys` et expose plutot :

```json
{
  "secondary_slot_candidates": [
    {
      "signal_key": "dignity:saturn:domicile:capricorn",
      "primary_slot": "dominant_cluster",
      "candidate_slot": "background_factors"
    }
  ]
}
```

Apres cette deduplication editoriale, un slot qui n'a plus aucune source
primaire est supprime du `reading_plan`.
Un signal qui n'etait plus qu'un candidat secondaire reste auditable uniquement
si le slot candidat est conserve par au moins une autre source primaire ; un
candidat secondaire seul ne suffit pas a conserver une section vide.

Pour eviter une lecture trop lisse, `main_tension_or_support` utilise maintenant
`aspect_context.dynamic_quality` et `aspect_context.primary_valence` pour
equilibrer les dynamiques. Si les premiers aspects selectionnes ne contiennent
aucune tension alors qu'un aspect actif porte `dynamic_quality = "tension"` ou
une valence comme `dynamic_challenging` ou `polarizing`, un des aspects est
remplace par cette tension. Symetriquement, si aucun appui n'est present alors
qu'un aspect actif porte `dynamic_quality = "flow"` ou une valence comme
`supportive` ou `harmonious`, un appui est reintegre. Le slot reste limite a
trois aspects.

Cette logique s'applique aussi quand le filtrage du payload route basic a du
liberer une place dans les 12 signaux actifs : un signal actif non essentiel
peut etre remplace par la meilleure tension forte disponible selon le garde-fou geometrique
carre/opposition, hors axes structurels d'angles et hors aspects angle-angle.
Les clusters et les marqueurs centraux ou expressifs restent proteges ; un signal
de dignite autonome peut en revanche ceder sa place si le budget est sature et
qu'aucune tension forte n'est encore active.

Depuis 2E.3, si aucune tension forte n'est disponible mais qu'un aspect fort
planete-planete ou planete-angle existe, le meme mecanisme preserve le meilleur
aspect fort disponible. `main_tension_or_support` n'est donc absent que
lorsqu'aucun aspect actif ou preservable ne reste apres l'exclusion des axes
structurels et des autres aspects angle-angle.

Depuis l'etape 3E, `natal_structured_v13` est le contrat
courant verrouille par trois niveaux complementaires :

- le JSON Schema
  `contracts/calculator/natal_structured_v13.schema.json`
  valide la forme du contrat moteur, les blocs obligatoires, les quatre angles,
  les bornes de score, `chart_context`, `house_axis_emphasis`,
  `lunar_phase_context`, `accidental_dignities`,
  `positions[].accidental_dignity_context` et
  `signals[].evidence.placement_context.accidental_dignity_context` pour les
  signaux `object_position:*` ;
- la fixture `tests/golden/natal_payload_v13_paris_1990.json` conserve un
  payload complet de reference pour le scenario Paris 1990 ;
- `tests/contract_basic_v8_tests.rs` valide les invariants metier du contrat
  courant v13.

`natal_structured_v12` reste historique avec `lunar_phase_context` uniquement.

Avant 3E, `natal_structured_v12` etait le contrat courant verrouille par trois
niveaux complementaires :

- le JSON Schema
  historique v12, retire du depot lors de la centralisation des contrats,
  valide la forme du contrat moteur, les blocs obligatoires, les quatre angles,
  les bornes de score, `chart_context`, `house_axis_emphasis`,
  `lunar_phase_context` et les contraintes schema exprimables.
  Il refuse aussi les champs semantiques de signal obligatoires a `null`, les
  contextes de position obligatoires a `null`, les proprietes parasites dans
  `aspect_context`, et les `visibility_context` mobiles sans altitude calculee
  ou sans flag `is_visible` booleen ;
- la fixture `tests/golden/natal_payload_v12_paris_1990.json` conserve un
  payload complet de reference pour le scenario Paris 1990 ;
- `tests/contract_basic_v8_tests.rs` validait alors les invariants metier du
  contrat courant v12 et des goldens historiques v8, v10 et v11 :
  sources de plan existantes, absence d'aspect angle-angle actif, conservation
  de `aspect:jupiter:uranus:opposition`, unicite des signaux primaires et
  garde-fous contre des sections autonomes `chart_emphasis` / `chart_context`,
  ainsi que la coherence des axes de maisons.

La review adversariale de cette stabilisation a ajoute des tests negatifs et a
resserre l'alignement entre schema et validation runtime. Un payload qui valide
le schema ne doit plus pouvoir contourner les champs obligatoires attendus par
`is_current_basic_payload`, et un payload runtime ne doit plus etre considere
courant si ses angles top-level ne sont pas exactement le quatuor canonique ou
si le `visibility_context` d'un signal de placement mobile contredit son
altitude calculee.

La regeneration complete du golden courant depend de Postgres et de Swiss
Ephemeris. Le test unitaire ne reconstruit donc pas le theme depuis le moteur.
Pour couvrir ce risque en CI ou en verification locale,
`scripts/verify_natal_v13_golden.ps1` lance le moteur avec le scenario golden
Paris / `1990-01-02T03:04:05Z`, puis compare une projection stable du payload
genere au golden v13 (les `signal_keys` actives sont triees avant comparaison :
l'ordre des 12 signaux n'est pas contractuel). Le script force les variables
d'environnement du scenario
golden et les restaure ensuite, afin d'eviter qu'un `ASTRAL_OUTPUT_MODE`,
`ASTRAL_PRODUCT_CODE` ou identifiant de referentiel deja present ne modifie la
verification. Il peut aussi comparer un fichier deja genere via :

```powershell
.\scripts\verify_natal_v13_golden.ps1 -GeneratedPayloadPath .\output\basic_payload_current.json
```

Les scripts historiques v8 a v12 restent disponibles pour comparer une
projection golden, mais ils ne lancent plus de validation JSON Schema depuis le
retrait des schemas historiques. `scripts/verify_basic_v8_golden.ps1` ne
regenere plus de payload depuis le moteur courant, car celui-ci produit
desormais `natal_structured_v13` lorsque les references lunaires, accidentelles
et secte sont chargees.

## Annexe historique - handoff LLM retire

Les anciennes versions du document decrivaient une section nommee "Contrat
canonique de handoff LLM" et des blocs redactionnels destines a piloter une
generation de texte. Ces blocs ne font plus partie du payload moteur courant.
Ils sont conserves uniquement comme historique de conception et ne doivent pas
etre utilises pour valider, regenerer ou consommer un payload courant.

Le moteur Rust produit un payload astrologique canonique en anglais technique :
faits calcules, contextes, dominantes, rulership, signaux et `reading_plan`.
La couche LLM externe construit son propre contrat de prompt a partir de ces
donnees. Elle decide de la langue cible, du format de sortie, des objectifs de
redaction, du ton et des garde-fous textuels. Aucune section LLM, aucun plan de
redaction et aucune consigne de style ne sont attendus dans le JSON moteur.

La validation de reutilisation des payloads existants force maintenant aussi :

- pour chaque signal `aspect:*`, un `aspect_context` avec famille, valence
  primaire eventuelle, modificateur d'intensite eventuel, qualite dynamique,
  phase, `valence_family` et flags tonal/intensite ;
- pour chaque signal `aspect:*`, au moins un effet interpretatif non vide parmi
  `primary_valence`, `intensity_modifier` ou `secondary_effect` ;
- des slots connus uniquement ;
- l'ordre canonique des slots du payload route basic ;
- un `reading_plan` non vide, sans slot vide, dont les sources primaires
  referencent des signaux existants et uniques ;
- `lunar_phase_context` present avec `phase_code`, `phase_family`,
  `sun_moon_angle_deg`, `distance_to_exact_phase_deg` et
  `phase_progress_ratio` ;
- l'angle Soleil-Lune recalcule depuis les longitudes du Soleil et de la Lune
  avec une tolerance de 0.01 degre ;
- l'angle tombe dans l'intervalle canonique du `phase_code` declare ;
- `related_signal_keys` limite aux signaux actifs `object_position:sun` et
  `object_position:moon` quand ces signaux existent ;
- les tags `lunar_phase` et `sun_moon_cycle` presents dans
  `lunar_phase_context.semantic_tags`.

## Persistance

Le payload canonique est serialize et upserte dans :

`astral_interpretation_generation_payloads`

La contrainte fonctionnelle est :

```text
(chart_calculation_id, product_code, language_id)
```

Le runtime ecrit aussi les signaux dans `astral_interpretation_signals`.
Avant chaque reecriture des signaux d'un calcul, les signaux existants du meme
`chart_calculation_id` sont passes en `suppressed`. Les signaux recalcules sont
ensuite re-upsertes avec leur etat courant. Cela evite qu'un ancien signal actif
reste visible apres un changement de format de cle ou de filtrage.

Pour les aspects, le calcul ephemeride persiste d'abord les faits geometriques
dans `astral_calculated_aspects` en appliquant les orbes canoniques
`astral_aspects.default_orb_deg`, bornes par `astral_aspect_families.max_default_orb_deg`
(validation `validate_aspect_definitions` + `major_aspect_family_reference` avant
le calcul). Avant de construire les signaux, le runtime relit ces aspects via
les joins de `repositories.rs` afin d'ajouter la famille et les effets
interpretatifs issus des referentiels. Ce meme chemin est utilise pour un calcul
frais et pour la regeneration d'un payload existant juge obsolete.

Dans cette table, `language_id` designe la langue canonique du payload, pas la
langue cible utilisateur. Pour le moteur Rust, le runtime ecrit toujours la
langue canonique `en`, afin de ne pas dupliquer le meme payload pour `fr`, `it`,
`es`, etc.

Les sorties localisees produites par le service LLM doivent etre stockees dans
une table separee :

`astral_interpretation_generated_outputs`

Cette table fait partie du schema canonique meme lorsqu'elle ne contient encore
aucune ligne. Son absence indique une base PostgreSQL non alignee avec `json_db`
et doit etre corrigee cote schema.

La contrainte fonctionnelle proposee est :

```text
(generation_payload_id, target_language_id, prompt_contract_version, provider_code, model_code)
```

Cette table porte la langue cible finale via `target_language_id`, ainsi que le
fournisseur, le modele, la version de prompt et la sortie structuree localisee.

Si un calcul idempotent est deja `completed`, le runtime tente de reutiliser le
payload existant. Il ne le reutilise que si le contrat enrichi est present :

- 12 signaux maximum ;
- au moins un signal ;
- `dignities` structurees presentes et coherentes avec les signaux
  `dignity:*` actifs ;
- `angles` top-level present avec exactement les quatre faits canoniques
  `ascendant`, `descendant`, `mc` et `ic`, leurs axes attendus
  (`horizontal` pour Ascendant/Descendant, `vertical` pour MC/IC), leurs
  oppositions attendues (`ascendant <-> descendant`, `mc <-> ic`), une longitude
  normalisee et une maison associee valide ; un signal
  `angle:ascendant:sign:*` actif doit aussi exister ;
- `chart_emphasis` present, avec au moins une dominante de signe, de maison et
  d'objet, chacune scoree, justifiee par des raisons non vides et triee par
  score decroissant dans sa famille ;
- positions avec `sign_code`, `sign_name`, `sign_context`, `house_context`,
  `house_modality`, `object_context` et `dignity_context` sous forme de tableau ;
  `motion_context` est requis pour les objets mobiles, mais les angles peuvent
  le laisser a `null` car ils n'ont pas d'etat de mouvement planetaire ;
  `visibility_context.horizon_position_id` est requis pour toutes les positions
  et `visibility_context.altitude_deg` est requis pour les corps non-angle ;
  pour ces corps, `visibility_context.source` doit etre
  `calculated_altitude` et `visibility_context.horizon_position` doit etre
  coherent avec le signe de l'altitude (`> 0` au-dessus, `< 0` en-dessous,
  `0` sur l'horizon) ;
  pour les angles, `visibility_context.source` doit rester `angle_context` et
  `visibility_context.altitude_deg` / `visibility_context.is_visible` doivent
  rester `null` ;
- signaux avec `evidence` objet non nul ;
- signaux avec `theme_code`, `summary`, `confidence_score`,
  `interpretive_hint`, `semantic_tags`, `source_weight` et
  `aggregation_group` non nuls et non vides quand le type est textuel ;
- aucun signal actif `aspect:*` entre deux angles ; les anciens payloads qui
  contiennent un aspect angle-angle actif sont regeneres ;
- signaux `angle:*` avec `evidence.fact_type = "chart_angle"` et
  `evidence.opposite_angle_code` court non vide ainsi que
  `evidence.opposite_angle_object_code` coherent avec
  `angles[].opposite_angle_code` ;
- signaux `aspect:*` avec `aspect_context` complet, au moins un effet
  interpretatif non vide, `dynamic_quality`, `phase_state`, `valence_family`,
  `is_tonal_valence` et `is_intensity_modifier` ;
- absence de signal `aspect:*` qui represente une opposition structurelle entre
  deux angles du meme `axis`, meme si l'ancien signal n'est pas marque
  `is_structural_axis` ;
- signaux de placement avec `evidence.placement_context` complet, incluant un
  `visibility_context` mobile dont `source = "calculated_altitude"`,
  `altitude_deg` est fini, `is_visible` est booleen, et `horizon_position` est
  coherent avec le signe de l'altitude ;
- signaux de placement avec `evidence.essential_dignities` sous forme de
  tableau ;
- signaux `dignity:*` rattaches a une entree correspondante dans
  `payload.dignities` ;
- pour chaque signal `dignity:*`, coherence stricte entre son `signal_key`, son
  evidence (`chart_object`, `sign_code`, `dignity_type`) et l'entree
  correspondante dans `payload.dignities` ;
- `reading_plan` present, non vide, compose de slots uniques, ordonnes, sans
  section vide, et de sources primaires qui existent dans les signaux du
  payload ;
- `chart_context` coherent avec la secte solaire, la source de visibilite du
  Soleil, les comptes d'hemisphere, `hemisphere_emphasis.count_scope =
  "mobile_chart_objects_only"` et les positions enrichies par altitude /
  horizon ;
- `chart_context.payload_contract.contract_version = "natal_structured_v13"` ;
- `lunar_phase_context` present, angle Soleil-Lune recalcule avec tolerance
  0.01 degre, `phase_code` coherent avec l'intervalle canonique,
  `related_signal_keys` limites aux signaux actifs Soleil/Lune, et tags
  `lunar_phase` et `sun_moon_cycle` dans `semantic_tags` ;
- `accidental_dignities` present, non vide, sans entree pour les angles, avec
  au moins une condition par evaluation, codes uniques par objet, scores bornes,
  `overall_score` recalcule depuis les `score_delta`, `overall_polarity` et
  `expression_quality` coherents, `related_signal_key` egal a
  `object_position:<object_code>` quand le signal de placement est actif ;
- `positions[].accidental_dignity_context` tableau (vide pour les angles) aligne
  avec `accidental_dignities` ;
- signaux `object_position:*` avec
  `evidence.placement_context.accidental_dignity_context` recopie depuis la
  position correspondante ;
- coherence recalculee entre conditions accidentelles et faits de position
  (`house_modality`, `motion_context`, `visibility_context`, proximite angle
  <= 10 degre, secte chart) ;
- `primary_signal_keys` aligne avec `source_signal_keys`, et
  `secondary_slot_candidates` coherents avec les slots conserves du
  `reading_plan` ;
- chaque signal primaire apparait dans un seul slot de `reading_plan`; les
  candidats editoriaux supplementaires passent par `secondary_slot_candidates` ;
- slots du `reading_plan` connus et dans l'ordre canonique du payload route
  basic ;
- absence d'anciens templates connus comme `by a opposition`.

Sinon, les signaux sont reconstruits depuis les positions persistantes et les
aspects persistants relus avec leur contexte interpretatif, puis le payload est
reecrit.

## Verification

### Migration des tests a la racine

Les tests Rust sont stockes dans le repertoire racine `tests/` et declares
comme cibles de tests d'integration dans `astral_calculator/Cargo.toml`.

Les modules `src/*.rs` ne contiennent plus de bloc `#[cfg(test)]` ni
`include!`. Les helpers controles par ces tests sont exposes explicitement
quand ils font partie du contrat verifie par la suite de tests.

Fichiers de tests migres :

- `tests/aspects_tests.rs`
- `tests/dignities_tests.rs`
- `tests/facts_tests.rs`
- `tests/idempotency_tests.rs`
- `tests/main_tests.rs`
- `tests/payload_tests.rs`
- `tests/runtime_tests.rs`
- `tests/signals_tests.rs`

Depuis `astral_calculator` :

```powershell
cargo test
cargo test --features swisseph-engine
cargo clippy --features swisseph-engine -- -D warnings
.\scripts\verify_natal_v13_golden.ps1
```

Le golden v13 compare une projection stable (dont `signal_keys` triees) ; il ne
substitue pas aux tests d'orbe dans `tests/aspects_tests.rs` (voir section 3F).

Avant un run contre PostgreSQL, verifier que le schema est aligne avec `json_db`
(au minimum `astral_aspect_families.expected_aspect_count`,
`astral_aspects.default_orb_deg` pour 3F, tables de scoring et catalogue pour
v13). En cas d'erreur SQL sur une colonne manquante :

```powershell
docker compose up -d
python scripts/patch_astral_aspect_families_expected_count.py
python scripts/patch_astral_aspects_default_orb_deg.py
# ou import complet :
python scripts/import_json_db_to_postgres.py
```

Run complet avec les valeurs d'exemple :

```powershell
$env:ASTRAL_BIRTH_DATETIME_UTC = "2024-06-15T12:00:00Z"
$env:ASTRAL_LATITUDE_DEG = "48.8566"
$env:ASTRAL_LONGITUDE_DEG = "2.3522"
$env:ASTRAL_EPHEMERIS_PATH = "..\ephe\se-2026a"
cargo run --features swisseph-engine
```

Pour ecrire un exemple inspectable dans `../output` :

```powershell
cargo run --features swisseph-engine -- --file
```

Le run attendu doit afficher le payload moteur courant route par
`product_code = "basic"`. Il doit contenir :

- `product_code = "basic"` ;
- un `chart_context` top-level avec le type de theme, les IDs de referentiels,
  le contrat de projection `natal_structured_v13`, la secte et la synthese
  d'hemisphere, dont `hemisphere_emphasis.count_scope =
  "mobile_chart_objects_only"` ;
- des positions avec `sign_code`, `sign_name`, `house_number`, `house_name`,
  `sign_context`, `house_context`, `house_modality`, `object_context` et
  `dignity_context` sous forme de tableau, vide quand aucune dignite n'est
  detectee ; `motion_context` est present pour les objets mobiles et peut etre
  `null` pour les angles ; `visibility_context` expose le contexte d'horizon
  exploitable avant synthese externe, avec `altitude_deg` calcule pour les corps mobiles et
  `horizon_position_id` renseigne pour toutes les positions ; pour les corps
  mobiles, `source` doit etre `calculated_altitude`, tandis que les angles
  restent en `angle_context` avec `altitude_deg = null` et `is_visible = null` ;
- une liste `angles` top-level avec exactement Ascendant, Descendant, MC et IC,
  reliee aux signes et maisons calcules, avec les axes `horizontal` /
  `vertical` attendus et `opposite_angle_code` resolu vers le code objet long
  correspondant quand il existe dans le payload ;
- des signaux `angle:*` dont `evidence.opposite_angle_object_code` expose le meme
  code objet long, tout en conservant le code court source dans
  `evidence.opposite_angle_code` ;
- une liste `dignities` top-level, vide ou non selon le theme, mais coherente
  avec les signaux `dignity:*` actifs ;
- un `chart_emphasis` top-level avec `dominant_signs`, `dominant_houses` et
  `dominant_objects` scorees et auditees par `reasons`, sans objet
  `placement`-only quand une vraie emphase existe par dignite, cluster,
  dominante de signe ou aspect fort, et sans amplification artificielle des
  angles par leurs axes structurels ;
- un `house_axis_emphasis` top-level avec au plus trois axes de maisons
  significatifs, audites par `house_scores`, `source_signal_keys`,
  `source_context_keys` et `reasons` ;
- un `lunar_phase_context` top-level avec phase, angle Soleil-Lune, progression
  et tags `lunar_phase` / `sun_moon_cycle` ;
- un bloc `accidental_dignities` top-level pour les objets mobiles avec au moins
  une condition detectee, et `positions[].accidental_dignity_context` (tableau
  vide pour les angles) ;
- des signaux `object_position:*` dont `evidence.placement_context` inclut
  `accidental_dignity_context` aligne avec la position ;
- au plus 12 signaux ;
- un `reading_plan` non vide ;
- un `reading_plan` sans slot vide et sans opposition structurelle d'angle dans
  `main_tension_or_support` ;
- des titres sans IDs techniques ;
- des champs semantiques 1B sur chaque signal ;
- un `aspect_context` sur chaque signal `aspect:*`, avec les modificateurs
  d'intensite separes de la valence primaire, et les flags
  `is_tonal_valence` / `is_intensity_modifier` renseignes ;
- aucun signal actif `aspect:ascendant:descendant:opposition` ou
  `aspect:mc:ic:opposition` produit par les axes structurels ;
- un `evidence.placement_context` complet sur chaque signal de placement,
  incluant `visibility_context` ;
- un `evidence.essential_dignities` tableau sur chaque signal de placement ;
- des signaux `dignity:*` seulement pour les dignites majeures significatives ;
- un cluster `cluster:<sign_code>:house_<number>` quand au moins trois objets
  partagent le meme signe et la meme maison ;
- des IDs conserves dans `evidence` ;
- une ecriture/upsert dans `astral_interpretation_generation_payloads`.

Le service LLM doit ensuite composer sa requete dans un module separe, par
exemple :

```json
{
  "target_language_code": "fr",
  "payload": {
    "...": "canonical English payload produced by the Rust engine"
  }
}
```

## Limites connues

Cette section transforme les reserves historiques en **decisions produit et techniques
explicites** avant branchement d'un service LLM. Le moteur v13 ne produit pas de
redaction finale : il calcule, structure et oriente la lecture.

Chaque entree porte une etiquette :

| Etiquette | Sens |
|-----------|------|
| `assumed_v13` | Limite volontaire du contrat moteur v13 ; non bloquante avant LLM |
| `llm_boundary` | Point que la couche LLM doit comprendre ; risque de mauvaise interpretation si ignore |
| `future_story` | Extension prevue ; nom court pour le backlog |
| `deprecated` | Ancienne formulation de limite devenue fausse, obsolete ou deplacee ailleurs |

Voir aussi l'etape **3G** (fin de document) pour les criteres d'acceptation de cette passe.

### `assumed_v13` — Perimetre moteur accepte

- **Angles factuels** — Les quatre angles sont exposes en `angles[]` et via des
  signaux `angle:*` (faits structurels, tags, poids). Il n'y a pas d'interpretation
  narrative autonome des angles au-dela de ces signaux et de leur slot
  `reading_plan` (`core_identity` pour l'Ascendant, MC en contexte secondaire).
- **Pas de signaux `rulership:*`** — Le bloc `rulership_context` (3B) expose
  maitres, chaines et receptions pour ponderation externe ; le moteur n'emet pas de
  signaux actifs `rulership:*`.
- **Pas de signaux `house_axis:*`** — `house_axis_emphasis` (3C) synthetise les
  axes de maisons significatifs en top-level ; aucun signal actif
  `house_axis:*` ni slot dedie dans `reading_plan`.
- **Clusters `sign_house` uniquement** — Seuls les regroupements
  `cluster:<sign_code>:house_<n>` (au moins trois objets, meme signe et maison)
  sont agreges comme signaux actifs.
- **Dignites essentielles majeures** — Signaux `dignity:*` limites a domicile,
  exaltation, detriment et chute ; regles et poids depuis PostgreSQL via
  `BasicPayloadCatalog`, sans terme, triplicite ni face (voir `future_story`).
- **Dignites accidentelles MVP** — Couverture des 15 conditions canoniques
  (maison, proximite angle, mouvement, horizon, secte) depuis
  `astral_accidental_dignity_condition_definitions`. Combustion, cazimi, hayz
  complet et paliers fins d'orbe de proximite angle (3° / 6°) sont exclus du
  contrat v13. L'orb de proximite angle vient de
  `chart_context.accidental_scoring` (snapshot catalogue accidentel).
- **Pas de traduction** — Libelles des referentiels consommes tels quels (langue
  des seeds / base). La langue cible et la localisation appartiennent au service
  LLM (`target_language_code` en entree de couche externe).
- **Pas de redaction LLM dans le moteur** — Aucun texte final utilisateur, aucun
  `drafting_plan`, `writing_contract` ni `writing_guidance` dans le JSON de sortie
  (voir objectif en tete de document).

### `llm_boundary` — A respecter avant branchement LLM

- **`summary` et `interpretive_hint`** — Phrases templatees et indices semantiques
  produits par le moteur (`signals[]`, parfois reprises en evidence). Ce ne sont
  **pas** des textes finaux affichables : matiere structuree pour la couche LLM,
  qui ne doit pas les recopier tels quels.
- **`reading_plan`** — Sequence de slots moteur (`slot`, titres, cles de signaux
  primaires/secondaires). Plan de **lecture** des faits calcules, pas un plan
  redactionnel obligatoire ni un sommaire d'article.
- **`product_code = "basic"`** — Cle legacy de routage (tables produit, chemins
  runtime, profils de scoring). Elle ne designe plus un payload « minimal » : la
  profondeur reelle est portee par `chart_context.payload_contract`
  (`calculation_scope`, `interpretation_scope`, `projection_depth`).
- **`default_major_orb_deg`** — Toujours present sur le profil produit / catalogue
  pour coherence, mais **n'alimente plus la geometrie** depuis 3F : orbes de
  detection depuis `astral_aspects.default_orb_deg` (famille `major`). Ne pas
  reutiliser ce champ pour recalculer ou valider des aspects cote LLM.
- **Ordre de `signals[]`** — Non contractuel. L'ordre de lecture recommande vient
  de `reading_plan` (slots et `primary_signal_keys`), pas de l'index du tableau
  `signals`.

### `future_story` — Backlog nomme

| Story | Description |
|-------|-------------|
| `essential_minor_dignities` | Triplicite, terme, face ; signaux et evidence dedies |
| `solar_conditions` | Combustion, cazimi, under beams |
| `hayz_complete` | Hayz au-dela du MVP secte / horizon actuel |
| `angle_proximity_orb_tiers` | Paliers fins d'orbe de proximite angle (ex. 3° / 6°) |
| `aspect_orb_rules_runtime` | Resolution de `astral_aspect_orb_rules` et orbes par systeme dans `astral_aspect_definitions` au runtime |
| `aspect_patterns` | Hubs, patterns, T-square, grand trine, structures aspectuelles avancees |
| `cluster_enrichment` | Clusters au-dela de `sign_house` (themes, dignites, autres regroupements) |

### `deprecated` — Reserves retirees

- **« Les aspects majeurs viennent de PostgreSQL » comme limite** — Etat nominal
  post-3F, documente en section 3F ; ce n'est plus une reserve mais le referentiel
  de detection.
- **« Les resumes / hints templatees » sans nuance** — Remplace par les entrees
  `llm_boundary` ci-dessus : le moteur assume des templates, la couche LLM assume
  la transformation en prose finale.

## Organisation du module payload

La construction du payload natal est maintenant portee par
`astral_calculator/src/features/natal/payload/build/` et exposee via le chemin
canonique `astral_calculator::features::natal::payload::build`.

- `mod.rs` orchestre la construction du payload moteur route basic.
- `angles.rs`, `chart_context.rs`, `dignities.rs`, `emphasis.rs`,
  `house_axes.rs`, `lunar_phase.rs`, `accidental_dignities.rs`, `rulership.rs`,
  `reading_plan.rs` isolent les blocs metier du payload.
- `signal_filters.rs` centralise les predicats partages sur les signaux et
  aspects.
- `json.rs` centralise les extractions defensives depuis les payloads JSON.
- `chart_context.rs` porte le contrat moteur courant (`natal_structured_v13`
  quand les references lunaires, accidentelles et secte sont injectees).

## Etape 3B - Rulership / dispositors context

Le payload natal route basic est passe a `natal_structured_v10` pour ajouter le
bloc top-level `rulership_context`. Ce bloc est contextuel : il sert de signal
structurel pour la couche applicative ou LLM externe sans devenir une section
autonome du payload moteur.

Le moteur lit les maitres de signes depuis la base via
`astral_object_sign_dignities`, filtre les dignites de type `domicile`, puis
resout les objets, signes, versions de reference et systemes doctrinaux par
jointure. Aucune correspondance signe -> maitre n'est codee dans le moteur.

`rulership_context` expose:

- `ascendant_ruler`, `mc_ruler` et `descendant_ruler` (optionnel, schema v13 — maître du signe sur le Descendant, ex. Taureau → Vénus) ;
- les maitres des signes et maisons dominants;
- les `dispositor_links` des objets mobiles;
- les `rulership_chains` limitees a une profondeur de 6 avec detection de cycle;
- les vrais `final_dispositors`;
- les `mutual_receptions` separees des final dispositors.

Pour les signes ayant plusieurs maitres selon les systemes doctrinaux, le bloc
expose a la fois `ruler_object_codes` et `ruler_sources[].object_code`. Ainsi,
chaque source doctrinale reste explicitement rattachee au maitre qu'elle
fournit, au lieu d'exposer une liste de sources ambiguë.

`rulership_context` est consomme comme contexte de ponderation externe : le
maitre de l'Ascendant peut servir l'identite, les maitres de dominantes peuvent
servir le cluster, `mc_ruler` la direction publique / carriere, et
`descendant_ruler` la sphère relationnelle (maison 7). Ces decisions
appartiennent a la couche LLM (`astral_llm`), pas au payload moteur.

Implementation calculateur :
`astral_calculator/src/features/natal/payload/build/rulership.rs`
(`angle_ruler("descendant", "relationship_angle_ruler", …)`). Test :
`basic_payload_exposes_rulership_context_from_reference_rules` dans
`tests/payload_tests.rs`.

### Etape 3B.1 - Coherence du referentiel et endpoints

La stabilisation 3B.1 corrige le referentiel moderne dans
`json_db/astral_object_sign_dignities.json`:

- Scorpion moderne -> Pluton;
- Verseau moderne -> Uranus;
- Poissons moderne -> Neptune;
- les detriments modernes opposes sont alignes avec ces domiciles.

Le golden v10 verrouille explicitement le cas Scorpion:

```json
{
  "ruler_object_codes": ["mars", "pluto"],
  "ruler_sources": [
    { "astral_system_code": "traditional", "object_code": "mars" },
    { "astral_system_code": "modern", "object_code": "pluto" }
  ]
}
```

Les terminaisons de chaines sont separees pour eviter toute ambiguite:

- `final_dispositors` contient uniquement les objets qui disposent d'eux-memes
  en fin de chaine;
- `mutual_receptions` contient les boucles a deux objets;
- les cycles plus longs restent visibles dans `rulership_chains` avec
  `termination = "cycle"`.

La validation runtime verifie que `final_dispositors` et `mutual_receptions`
derivent exactement de `rulership_chains`. Un payload dont les endpoints sont
coherents en forme JSON mais incoherents avec les chaines est rejete par
`is_current_basic_payload`.

La relecture des payloads persistants est compatible avec cette evolution de
contrat: si un ancien payload stocke expose encore l'ancienne forme d'endpoint
qui melangeait final dispositor et reception mutuelle, il est considere comme
obsolete et le runtime reconstruit un payload courant depuis les faits
persistes au lieu d'echouer au demarrage.

La reutilisation d'un payload persiste compare aussi les `ruler_sources`
completes avec les domiciles relus depuis PostgreSQL pour la version de
reference courante: systeme, type de dignite, objet, poids et flag primaire.
Si la table `astral_object_sign_dignities` a ete resynchronisee apres une
correction de referentiel, un payload structurellement valide mais construit
avec d'anciennes sources de maitrise est rejete et reconstruit.

Artefacts ajoutes:

- schema historique `natal_structured_v10` retire du depot lors de la
  centralisation des contrats calculateur ;
- `tests/golden/natal_payload_v10_paris_1990.json`;
- `scripts/verify_natal_v10_golden.ps1`.

Ce decoupage reste volontairement simple: les donnees doctrinales restent dans
les fichiers `json_db` et sont lues par la base; aucune correspondance
signe -> maitre n'est codee en Rust. Les fonctions gardent une portee limitee
au module quand elles ne font pas partie de l'API publique.

## Organisation du module signals

L'agregation des signaux est maintenant portee par
`astral_calculator/src/features/natal/signals/` et exposee via le chemin
canonique `astral_calculator::features::natal::signals`.

- `mod.rs` conserve l'orchestration de `aggregate_basic_signals`.
- `constants.rs` centralise les constantes partagees du module.
- `angles.rs`, `positions.rs`, `dignity.rs`, `dignity_helpers.rs`,
  `aspect_signals.rs` et `clusters.rs` isolent la construction des familles de
  signaux.
- `limits.rs` regroupe les regles de suppression, preservation et remplissage
  de la limite du payload route basic.
- `relations.rs`, `context.rs`, `tags.rs` et `utils.rs` gardent les helpers
  transverses limites au module.

Le contrat public reste limite a:

- `aggregate_basic_signals`;
- `BASIC_MAX_ACTIVE_SIGNALS`;
- `indefinite_article`.

Les sous-modules n'utilisent pas d'import global `use super::*`: chaque fichier
declare ses dependances explicitement. Les helpers purement locaux restent
prives au fichier, et les helpers partages entre sous-modules utilisent
`pub(super)` uniquement quand c'est necessaire.

Le fichier racine `astral_calculator/src/aspects.rs` reste separe du
module `signals/aspect_signals.rs`: le premier detecte les faits d'aspects
depuis les positions calculees, alors que le second transforme un `AspectFact`
en contexte de signal du payload route basic. Les fusionner melangerait le calcul des faits et
la preparation editoriale du payload.

Ce refactor reste strictement structurel: aucune nouvelle donnee canonique n'a
ete ajoutee en dur et le comportement conserve est valide par:

```powershell
cargo fmt --manifest-path astral_calculator/Cargo.toml
cargo clippy --manifest-path astral_calculator/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path astral_calculator/Cargo.toml
```

## Organisation du module runtime

`astral_calculator/src/runtime.rs` a ete remplace par le dossier
`astral_calculator/src/runtime/` afin de separer les responsabilites
runtime sans modifier l'API publique `astral_calculator::runtime`.
Le module reste une couche d'orchestration: il ne porte pas de donnees
canoniques applicatives et ne contourne pas les referentiels lus depuis la base.

- `mod.rs` conserve les exports publics historiques :
  `ChartCalculationRuntimeService`, `RuntimeError`,
  `is_current_basic_payload`, `validate_calculation_references`,
  `validate_chart_object_signal_profiles` et `validate_house_axis_references`.
- `error.rs` isole `RuntimeError` et ses codes d'erreur stables.
- `service.rs` orchestre le calcul natal route basic, l'idempotence, la persistance
  et la regeneration des payloads obsoletes.
- `references.rs` regroupe les validations des references chargees depuis la
  base de donnees et des profils de scoring des objets.
- `payload_freshness.rs` expose la facade `is_current_basic_payload` et compose
  les validations de reutilisation.
- `payload_freshness/chart_context.rs` verifie le contrat moteur courant
  `natal_structured_v13`.
- `payload_freshness/lunar_phase.rs` verifie `lunar_phase_context` et l'angle
  Soleil-Lune recalcule.
- `payload_freshness/accidental_dignities.rs` verifie `accidental_dignities`,
  les resumes de position, la recopie dans les signaux de placement et la
  coherence conditions / faits.
- `payload_freshness/angles.rs` verifie les quatre angles canoniques et leurs
  preuves.
- `payload_freshness/aspects.rs` verifie le contexte interpretatif des aspects
  et rejette les aspects d'axes structurels ou angle-angle.
- `payload_freshness/dignities.rs` verifie la coherence entre dignites
  structurees et signaux `dignity:*`.
- `payload_freshness/emphasis.rs` verifie les dominantes de signe, maison et
  objet.
- `payload_freshness/rulership.rs` verifie la structure du contexte de maitrise
  et des chaines de dispositors.
- `payload_freshness/house_axes.rs` verifie la structure, la coherence calculee
  et les sources de `house_axis_emphasis`.
- `payload_freshness/placements.rs` verifie les contextes de positions et de
  signaux de placement, dont le `visibility_context` mobile recopie dans
  `evidence.placement_context`.
- `payload_freshness/plan.rs` verifie `reading_plan` et la coherence de ses
  sources.
- `runtime/references.rs` valide les definitions d'aspects majeurs avant calcul
  (`validate_aspect_definitions`, plafond `max_default_orb_deg` depuis la base).
  La fraicheur des payloads reutilises ne revalide pas les orbes des faits deja
  persistes dans `astral_calculated_aspects` (hors perimetre 3F).
- `payload_freshness/json.rs` et `payload_freshness/text.rs` regroupent les
  helpers transverses limites a la validation de reutilisation.

Ce decoupage reste strictement structurel: aucune nouvelle donnee canonique n'a
ete ajoutee en dur, les chemins publics existants restent disponibles, et les
tests runtime valident le comportement conserve. Les helpers internes restent
prives au fichier ou `pub(super)` quand ils sont partages entre sous-modules.

## 3C - House axis emphasis

L'etape 3C a porte le contrat a `natal_structured_v11` avec un nouveau bloc
top-level `house_axis_emphasis` (supersede par `natal_structured_v12` depuis
l'etape 3D). Ce bloc reste dans le perimetre moteur: il synthetise les
axes de maisons significatifs sans creer de slot `reading_plan`, sans signal
`house_axis:*`, et sans instruction de redaction LLM.

Les axes utilises viennent des tables canoniques existantes:

- `astral_house_axis_definitions`;
- `astral_house_axis_members`;
- `astral_houses` pour les numeros de maisons et `theme_code`.

Le repository expose `house_axis_references`, puis le runtime les injecte dans
`build_basic_payload_with_references`. Le builder `payload/house_axes.rs` croise
les references d'axes avec les positions, angles, dignites, `chart_emphasis`,
signaux actifs et `rulership_context`.

Chaque item expose:

- `axis_code`, `houses`, `theme_codes`;
- `house_scores` pour l'audit par maison;
- `primary_house`, `secondary_house`, `axis_score`, `polarity_balance`;
- `source_signal_keys`, filtres sur les signaux actifs existants;
- `source_context_keys`, `reasons`, `interpretive_hint`.

`interpretive_hint` est aligne sur `polarity_balance`: un axe dominant d'un
cote parle d'activation principale par la maison dominante et de contrepoint
secondaire par la maison opposee; un axe equilibre parle explicitement des deux
poles fortement actifs. Le hint reste factuel et moteur, sans instruction LLM.

Quand un signal d'aspect actif relie un objet place dans chaque maison de
l'axe, le builder ajoute la raison `cross_axis_aspect` au niveau de l'axe et
dans les deux entrees `house_scores[].reasons`. Cette raison n'ajoute pas de
bonus de score supplementaire: elle explique pourquoi l'aspect deja source est
structurant pour la polarite.

Les scores sont bornes entre 0 et 1. Le score d'axe combine la maison la plus
forte et une part secondaire de la maison opposee. Le payload conserve au plus
trois axes, tries par `axis_score` descendant, et ne remonte pas d'axe
`weak_axis`.

La validation runtime refuse les payloads v10 comme obsoletes et verifie:

- `chart_context.payload_contract.contract_version = "natal_structured_v11"`;
- presence et taille de `house_axis_emphasis`;
- correspondance stricte entre `axis_code`, paires de maisons et `theme_codes`
  canoniques;
- scores bornes;
- coherence calculee de `axis_score`, `primary_house`, `secondary_house` et
  `polarity_balance` avec `house_scores`;
- coherence exacte de `interpretive_hint` avec `polarity_balance`;
- coherence de `cross_axis_aspect` avec un signal d'aspect actif reliant un
  objet dans chaque maison de l'axe;
- `source_signal_keys` existants dans `signals`;
- absence de doublons dans les sources d'axe;
- tri descendant et absence d'axe faible.

Les references d'axes chargees depuis la base sont validees avant construction
du payload: le runtime attend exactement les six axes canoniques du contrat v11,
avec leurs maisons opposees et leurs themes de maisons correspondants. Une base
incomplete ou incoherente echoue donc avant persistance d'un payload v11.

Artefacts historiques de l'etape 3C :

- schema historique `natal_structured_v11` retire du depot lors de la
  centralisation des contrats calculateur ;
- `tests/golden/natal_payload_v11_paris_1990.json`;
- `scripts/verify_natal_v11_golden.ps1`;
- tests de non-regression dans `tests/payload_tests.rs`,
  `tests/runtime_tests.rs` et `tests/contract_basic_v8_tests.rs`.

Le contrat courant et ses artefacts de verification sont documentes dans les
sections 3E et 3F et dans `Fichiers concernes`.

## 3E - Accidental dignity MVP

Le contrat courant passe a `natal_structured_v13` avec un bloc top-level
`accidental_dignities` organise par objet mobile. Ce bloc expose les
conditions accidentelles deja calculables avec les donnees presentes : modalite
de maison, proximite aux angles, mouvement (retrograde et stationnaire
uniquement — pas de condition `direct_motion`), horizon local et secte MVP.

### Gate de version et references

Le builder choisit `natal_structured_v13` uniquement si les trois conditions
suivantes sont reunies :

- references lunaires injectees et `lunar_phase_context` construit ;
- references accidentelles non vides (`astral_accidental_dignity_condition_definitions`) ;
- references secte non vides (`astral_object_sect_affinities`).

Sinon le moteur reste en `natal_structured_v12` (phase lunaire seule) ou
`natal_structured_v11` (sans phase lunaire). Le service runtime charge toujours
les trois jeux de references et appelle `build_basic_payload_with_accidental_references`.

Validations au demarrage (`references.rs`) :

- exactement 15 codes de condition (`ACCIDENTAL_CONDITION_CODES`) ;
- exactement 7 objets de secte MVP (`sun`, `jupiter`, `saturn`, `moon`, `venus`,
  `mars`, `mercury`).

### Perimetre moteur strict

- pas de famille de signaux `accidental_dignity:*` ;
- pas de reranking massif de `chart_emphasis` : seule la raison
  `accidental_context` peut etre ajoutee aux objets deja presents dans
  `dominant_objects` ;
- pas de `llm_handoff_contract`, `drafting_plan` ni `writing_guidance` ;
- pas de persistance dediee dans `astral_calculated_condition_matches` ni
  `astral_calculated_dignity_evaluations` (hors scope 3E).

### Enrichissements de projection

- `accidental_dignities[]` : evaluations par objet mobile avec au moins une
  condition, triees par `object_code` ;
- `positions[].accidental_dignity_context` : resume (`condition_code`,
  `condition_family`, `polarity`, `strength_score`) ; tableau vide pour les
  angles ;
- `signals[].evidence.placement_context.accidental_dignity_context` pour les
  signaux actifs `object_position:*` uniquement (les signaux `angle:*` ne
  portent pas ce champ dans le schema v13).

Structure type d'une evaluation :

```json
{
  "object_code": "mars",
  "object_name": "Mars",
  "overall_score": 0.83,
  "overall_polarity": "fortified",
  "expression_quality": "strong_external_manifestation",
  "related_signal_key": "object_position:mars",
  "conditions": [
    {
      "condition_code": "angular_house",
      "condition_family": "house_modality",
      "polarity": "dignity",
      "strength_score": 0.75,
      "score_delta": 0.25,
      "source": { "house_modality_code": "angular" },
      "interpretive_hint": "Object placed in an angular house."
    }
  ]
}
```

### Conditions MVP (canon DB)

| Code | Famille | Declencheur moteur |
|------|---------|-------------------|
| `angular_house` | `house_modality` | `house_modality_code = angular` |
| `succedent_house` | `house_modality` | `succedent` |
| `cadent_house` | `house_modality` | `cadent` |
| `near_ascendant` | `angle_proximity` | distance <= 10 degre a l'Ascendant |
| `near_descendant` | `angle_proximity` | idem Descendant |
| `near_mc` | `angle_proximity` | idem MC |
| `near_ic` | `angle_proximity` | idem IC |
| `retrograde_motion` | `motion` | `motion_context.is_retrograde = true` |
| `stationary_motion` | `motion` | `motion_context.is_stationary = true` |
| `above_horizon` | `horizon` | `visibility_context.horizon_position_id` |
| `below_horizon` | `horizon` | idem |
| `on_horizon` | `horizon` | idem |
| `sect_affinity_match` | `sect` | affinite objet = `chart_context.sect.chart_sect` |
| `sect_affinity_mismatch` | `sect` | affinite opposee |
| `sect_affinity_variable_unresolved` | `sect` | affinite variable non resolue (ex. Mercure) |

Les `score_delta` et `strength_score` viennent exclusivement de
`json_db/astral_accidental_dignity_condition_definitions.json`. L'orbe de
proximite aux angles et la baseline `0.5` viennent de
`astral_accidental_scoring_params` ; les paliers de polarite globale viennent de
`astral_accidental_overall_polarity_bands`. Les paliers d'orb 3 degre / 6 degre
avec scores differencies ne sont pas implementes (MVP : un seul orbe max).

Detection des angles pour la proximite : longitude depuis `positions` dont
`role` ou `role_label` indique un angle (`is_angle` dans le builder et la
freshness).

Score global par objet :

- `raw_score = somme(score_delta)` ;
- `overall_score = round4(clamp(0.5 + raw_score, 0.0, 1.0))` ;
- `overall_polarity` (seuils inclusifs sur `overall_score`) :
  - `fortified` : score >= 0.70 ;
  - `mixed_or_contextual` : 0.45 <= score < 0.70 ;
  - `weakened` : 0.30 <= score < 0.45 ;
  - `strongly_weakened` : score < 0.30.
  Exemple golden Paris : Mercure a `overall_score = 0.28` avec
  `cadent_house`, `retrograde_motion` et `below_horizon` => `strongly_weakened`.
  Pluton, lui, est `fortified` (`angular_house`, `near_ascendant`).
- `expression_quality` derive de la polarite (`strong_external_manifestation`,
  etc.) ;
- `related_signal_key = object_position:<code>` seulement si le signal de
  placement est actif dans les 12 signaux retenus.

### Reutilisation runtime (`is_current_basic_payload`)

Les payloads v12 sans `accidental_dignities` sont obsoletes et regeneres.
La freshness `accidental_dignities.rs` verifie notamment :

- bloc non vide, sans evaluation pour un angle ;
- codes de condition connus, uniques par objet ;
- `overall_score` recalcule depuis les deltas ;
- alignement `accidental_dignities` <-> `positions[].accidental_dignity_context`
  <-> `signals[].evidence.placement_context.accidental_dignity_context` ;
- recalcul des conditions depuis les faits de position (maison, mouvement,
  horizon, orb angle, secte).

### Golden Paris 1990 (v13)

Fixture : `tests/golden/natal_payload_v13_paris_1990.json`.

Cas verifies dans `tests/contract_basic_v8_tests.rs` :

- Mars : `angular_house`, `sect_affinity_match` ;
- Jupiter : `retrograde_motion` ;
- Pluton : `near_ascendant`, `overall_polarity = fortified` ;
- Mercure : `overall_score = 0.28`, `overall_polarity = strongly_weakened` (seuil
  `< 0.30`, pas `weakened`) ;
- aucune entree accidentelle pour les angles ;
- rejet runtime des payloads v12, scores incoherents, codes inconnus, doublons
  de conditions, contextes signaux/positions desynchronises.

### Review adversariale (corrections integrees)

- gate v13 exige les trois jeux de references, pas seulement les conditions
  accidentelles ;
- validation stricte des 15 codes, familles, polarites, bornes de score ;
- sync obligatoire signaux `object_position:*` <-> positions ;
- detection angle alignee builder + freshness (`role` + `role_label`) ;
- schema v13 : `accidental_dignity_context` requis sur preuve de placement
  objet, pas sur signaux angle ;
- tests negatifs supplementaires dans `contract_basic_v8_tests.rs` et
  `payload_tests.rs`.

### Hors perimetre 3E

- combustion, cazimi, under beams, hayz complet, rejoicing ;
- conditions heliacales fines, vitesse relative avancee ;
- dignites mineures essentielles (terme, triplicite, face) ;
- aspects aux maitres ou dispositors comme dignite accidentelle ;
- tables de persistance `astral_calculated_condition_matches` /
  `astral_calculated_dignity_evaluations`.

### Artefacts

- `astral_calculator/src/features/payload/accidental_dignities.rs` ;
- `astral_calculator/src/runtime/payload_freshness/accidental_dignities.rs` ;
- `contracts/calculator/natal_structured_v13.schema.json` ;
- `tests/golden/natal_payload_v13_paris_1990.json` ;
- `scripts/verify_natal_v13_golden.ps1` ;
- tests dans `tests/payload_tests.rs`, `tests/runtime_tests.rs`,
  `tests/contract_basic_v8_tests.rs`.

## 3F - Orbes d'aspects canoniques

L'etape 3F ne change pas le contrat JSON (`natal_structured_v13` reste courant).
Elle verrouille la source des orbes de **detection** des aspects majeurs sur la
base de donnees, conformement a la regle « canonique = PostgreSQL ». Elle ne
modifie ni `aspect_context` (2C), ni le filtrage des signaux actifs au-dela de
ce qui existait deja via `aspect_min_strength` du profil produit.

### Perimetre moteur

- catalogue des aspects majeurs entierement en base (`astral_aspects` +
  `astral_aspect_families`) : codes, angles, orbes, effectif attendu, plafond
  d'orbe par famille ;
- orbes de detection par aspect depuis `astral_aspects.default_orb_deg` ;
- validation stricte du referentiel majeur avant calcul ephemeride ;
- aucune constante Rust de liste de codes/angles ni de plafond d'orbe (`15` vit
  dans `json_db/astral_aspect_families.json`) ;
- pas de repli `default_major_orb_deg` du profil dans `detect_aspects` ;
- pas de nouveau bloc top-level, pas de signal `aspect:*` supplementaire, pas de
  changement de `reading_plan`.

### Referentiel

Sources canoniques :

| Table / seed | Role |
|--------------|------|
| `astral_aspect_families` / `json_db/astral_aspect_families.json` | Metadonnees par famille (`expected_aspect_count`, `max_default_orb_deg`) |
| `astral_aspects` / `json_db/astral_aspects.json` | Definition de chaque aspect (`code`, `angle`, `family`, `default_orb_deg`) |

Metadonnees famille `major` (seed actuel) :

| Champ | Valeur seed |
|-------|-------------|
| `expected_aspect_count` | 5 |
| `max_default_orb_deg` | 15.0 |

Lignes `astral_aspects` avec `family = 'major'` (seed actuel) :

| `code` | `angle` | `default_orb_deg` (seed) |
|--------|---------|--------------------------|
| `conjunction` | 0 | 8.0 |
| `sextile` | 60 | 6.0 |
| `square` | 90 | 6.0 |
| `trine` | 120 | 6.0 |
| `opposition` | 180 | 8.0 |

Les aspects `family != 'major'` ne sont pas lus par `aspect_definitions()` et
restent hors detection MVP.

Distinction importante :

- **orbe de detection** : `astral_aspects.default_orb_deg` (3F) ;
- **seuil signal actif** : `astral_basic_product_scoring_profiles.aspect_min_strength`
  (deja migre dans le catalogue produit) ;
- **`default_major_orb_deg`** : toujours present sur le profil `basic` / v13 pour
  coherence du catalogue, mais n'est plus passe a `EphemerisEngine::calculate_natal`
  ni utilise par `detect_aspects`.

Les orbes observes (`AspectFact.orb_deg`, `calculation_notes_json.orb_limit_deg`)
restent des faits runtime calcules a partir des longitudes ; ils ne sont pas
persistes comme referentiel dans `astral_aspect_orb_rules`.

### Runtime

Point d'entree : `ChartCalculationRuntimeService::calculate_natal_basic` dans
`runtime/service.rs`.

Chaine liee aux orbes (apres validation des profils de signaux des objets actifs) :

1. `major_aspect_family_reference()` — lit `expected_aspect_count` et
   `max_default_orb_deg` pour `name = 'major'` ;
2. `aspect_definitions()` — `SELECT` sur `astral_aspects` avec `INNER JOIN astral_aspect_families`
   (`family = 'major'`), exposant aussi `max_default_orb_deg` sur chaque ligne ;
3. `basic_payload_catalog(product_code, "natal_structured_v13", reference_version_id)` ;
4. `validate_aspect_definitions(&aspects, product_orb, expected_count, max_orb)` :
   - effectif des lignes chargees = `expected_aspect_count` ;
   - chaque ligne a `family = 'major'`, `max_default_orb_deg` coherent avec la
     famille, `id`/`code` uniques, `name` non vide ;
   - `angle` fini dans `[0, 180]` (depuis `astral_aspects`) ;
   - `default_orb_deg` present, fini, dans `(0, max_default_orb_deg]` ;
   - `default_major_orb_deg` du profil : sanity check uniquement (`<= max_orb`).
5. `EphemerisEngine::calculate_natal(..., &aspect_definitions, ...)` — dans
   `ephemeris.rs`, `detect_aspects(&positions, aspects)` lit chaque orbe via
   `canonical_aspect_orb_deg` et propage `aspect.family` dans `AspectFact.aspect_family` ;
6. persistance des faits dans `astral_calculated_aspects` (`orb_deg` observe,
   `calculation_notes_json.orb_limit_deg` = orbe canonique applique) ;
7. relecture SQL + enrichissement interpretatif (2C) avant signaux `aspect:*`.

Reutilisation d'un calcul `completed` : les aspects geometriques deja persistes
ne sont pas recalcules ; seuls les payloads juges obsoletes repassent par le moteur
complet.

Fonctions et modules :

| Role | Fichier |
|------|---------|
| Famille majeurs | `repositories.rs` — `major_aspect_family_reference()` |
| Lecture referentiel | `repositories.rs` — `aspect_definitions()` (JOIN famille) |
| Validation | `runtime/references.rs` — `validate_aspect_definitions` |
| Detection | `aspects.rs` — `canonical_aspect_orb_deg`, `detect_aspects` |
| Calcul natal | `ephemeris.rs` — `SwissEphemerisEngine::calculate_natal` (sans `default_major_orb_deg`) |
| Orchestration | `runtime/service.rs` — `calculate_natal_basic` |

Erreurs typiques :

- SQL `column "default_orb_deg" does not exist` → schema PostgreSQL non aligne ;
- `expected N major aspect definitions from astral_aspect_families, found M` →
  effectif `astral_aspects` (famille major) different de
  `astral_aspect_families.expected_aspect_count` ;
- `missing major aspect family reference` / `missing expected_aspect_count` /
  `invalid max_default_orb_deg for major aspect family` → metadonnees famille
  absentes ou invalides ;
- `inconsistent max_default_orb_deg for major aspect ...` → JOIN incoherent entre
  aspect et famille ;
- `missing default_orb_deg for major aspect ...` / `invalid default_orb_deg ...` ;
- `invalid angle for major aspect ...` → angle hors `[0, 180]` ou non fini ;
- `invalid product default_major_orb_deg (sanity check only; ...)` → profil
  `astral_basic_product_scoring_profiles` incoherent, independant des orbes par aspect.

Synchronisation PostgreSQL :

```powershell
docker compose up -d
python scripts/patch_astral_aspect_families_expected_count.py
python scripts/patch_astral_aspects_default_orb_deg.py
# ou, si plusieurs tables/colonnes manquent :
python scripts/import_json_db_to_postgres.py
```

Les scripts de patch utilisent `docker compose exec postgres psql` lorsque `psql`
n'est pas installe sur l'hote (cas habituel avec Postgres dans Docker). Un `psql`
local reste utilise s'il est dans le `PATH` et que `DATABASE_URL` est defini.

Le script `patch_astral_aspect_families_expected_count.py` assure
`expected_aspect_count` et `max_default_orb_deg` (major : 5 et 15°).
`patch_astral_aspects_default_orb_deg.py` assure `default_orb_deg` sur chaque
aspect, verifie l'effectif des majeurs contre `expected_aspect_count`, et refuse
tout `default_orb_deg` strictement superieur au `max_default_orb_deg` de la
famille `major`. L'import complet recree les tables `json_db` (DROP + INSERT).

### Hors perimetre 3F

- resolution prioritaire de `astral_aspect_orb_rules` (paires, luminaires, angles,
  contexte `natal`) ;
- aspects mineurs et avances ;
- modification du contrat v13, des familles de signaux ou de `aspect_context` ;
- revalidation des orbes sur payloads reutilises deja `completed` (les faits
  `astral_calculated_aspects` restent ceux du calcul initial).

### Tests

Le golden `tests/golden/natal_payload_v13_paris_1990.json` et
`scripts/verify_natal_v13_golden.ps1` ne suffisent pas a verrouiller les cinq
orbes : le budget `max_active_signals` (12) ne laisse en pratique qu'un petit
nombre de signaux `aspect:*` actifs sur Paris (souvent un seul, par ex. opposition
avec `orb_limit_deg = 8.0` dans les notes de calcul). La projection golden trie
les `signal_keys` avant diff (ordre non contractuel).

Couverture dediee 3F :

**`tests/common/json_db.rs`** — charge `json_db/astral_aspects.json` et
`json_db/astral_aspect_families.json` via `include_str!` (pas de derive entre
fixtures et seed).

**`tests/aspects_tests.rs`** :

- `json_db_seed_major_aspects_match_runtime_validation` — le seed JSON passe
  `validate_aspect_definitions` (effectif + `max_default_orb_deg` famille) ;
- `canonical_major_aspect_orbs_match_json_db_seed` — seuil inclus / exclu et
  `orb_limit_deg` pour chaque majeur du seed ;
- `detect_aspects_applies_each_canonical_orb_with_full_major_set` ;
- `detect_aspects_uses_per_aspect_orb_not_product_fallback` ;
- `canonical_aspect_orb_deg_rejects_orb_above_family_max` ;
- `aspect_phase_uses_relative_speed` ;
- `structural_angle_axes_are_not_detected_as_aspects`.

**`tests/runtime_tests.rs`** :

- `validate_aspect_definitions_accepts_canonical_major_orbs` ;
- `validate_aspect_definitions_rejects_missing_orb` ;
- `validate_aspect_definitions_rejects_zero_orb` ;
- `validate_aspect_definitions_rejects_excessive_orb` ;
- `validate_aspect_definitions_rejects_non_finite_orb` ;
- `validate_aspect_definitions_rejects_duplicate_aspect_id` ;
- `validate_aspect_definitions_rejects_incomplete_major_set` ;
- `validate_aspect_definitions_rejects_extra_major_aspect_count` ;
- `validate_aspect_definitions_rejects_invalid_major_aspect_angle` ;
- `validate_aspect_definitions_rejects_inconsistent_family_max_orb` ;
- `validate_aspect_definitions_rejects_invalid_product_fallback`.

**Catalogue de tests** : depuis la vague du 2026-06-21, `test_catalog()` vit
dans `tests/common/natal_catalog.rs` et n'est plus appele par `src/`. Il
conserve `default_major_orb_deg: 8.0` pour les tests hors DB ; ce n'est pas le
chemin production et n'alimente pas `detect_aspects`.

**Vague 2026-06-21 - retrait du fallback payload -> test catalog**

- `astral_calculator/src/features/natal/payload/build/mod.rs` exige
  desormais un `BasicPayloadCatalog` explicite sur tous les builders publics ;
  aucun fallback vers un catalogue code en dur n'est conserve dans `src/`.
- Le fixture builder natal a ete deplace vers `tests/common/natal_catalog.rs`,
  puis tous les tests racine concernes ont ete reconnectes a ce helper.
- Verification de fermeture du slice :
  `cargo test -p astral_calculator --test payload_tests`,
  `cargo test -p astral_calculator --test runtime_tests`,
  `cargo test -p astral_calculator --test natal_reuse_policy_tests`,
  `cargo test -p astral_calculator --test refactor_governance_tests`.
- Reviews :
  `docs/reviews/astral_calculator_refactor/REV-NATAL-TEST-CATALOG-FALLBACK-2026-06-21.md`,
  `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-NATAL-TEST-CATALOG-FALLBACK-2026-06-21.md`.
  Cloture review : Aucun finding ouvert.

### Artefacts

- `json_db/astral_aspects.json` ;
- `json_db/astral_aspect_families.json` ;
- `scripts/patch_astral_aspect_families_expected_count.py` ;
- `scripts/patch_astral_aspects_default_orb_deg.py` ;
- `astral_calculator/src/aspects.rs` ;
- `astral_calculator/src/runtime/references.rs` ;
- `astral_calculator/src/runtime/mod.rs` ;
- `astral_calculator/src/application/natal_runtime_service.rs` ;
- `astral_calculator/src/ephemeris.rs` ;
- `astral_calculator/src/infra/db/runtime_repository.rs` ;
- `tests/common/json_db.rs` ;
- `tests/aspects_tests.rs` ;
- `tests/runtime_tests.rs` ;
- `scripts/verify_natal_v13_golden.ps1` (projection stable, complementaire).

## 4A — Engine input contract and dual output envelope

Objectif : separer explicitement la vue **audit** (payload moteur exhaustif) de la
vue **LLM** (projection stable, epuree, parametrable par niveau), sans que le
niveau de projection influence le calcul brut.

### Contrats JSON

- `contracts/calculator/astro_engine_request_v1.schema.json` :
  entree moteur (`calculation.type`, `birth.date/time/timezone`, localisation,
  `projection.level`) ;
- `contracts/calculator/astro_engine_response_v1.schema.json` :
  enveloppe de sortie (`request_echo`, `calculation_result`, `audit_payload`,
  `llm_payload`) ;
- `contracts/calculator/llm_projection_natal_v1.schema.json` :
  structure fixe de la projection LLM (cles stables ; la richesse varie par
  tableaux et limites, pas par schema).

### Donnees canoniques

- `json_db/astral_llm_projection_profiles.json` : profils nommes
  `compact`, `standard`, `rich`, `expert` pour `llm_projection_natal_v1`
  (limites documentees en table dans la section **4B** ;
  `max_background_placements`, `max_accidental_conditions_per_object` ajoutes en 4B).

### Code

- `astral_calculator/src/engine/` : types requete/reponse, resolution
  timezone (`chrono-tz`), mapping vers `NatalChartInput`, assemblage de
  `AstroEngineResponse` ;
- `astral_calculator/src/features/llm_projection/` : mapper
  `natal_structured_v13` → `llm_projection_natal_v1` (voir section **4B** pour
  l'architecture `builder` / `dynamics` / `clean_text` et les regles de
  humanisation) ;
- `ChartCalculationRuntimeService::calculate_natal_engine` : calcule toujours le
  payload audit complet via `calculate_natal_basic`, puis projette selon
  `projection.level` uniquement pour `llm_payload`.

### Regles

- `projection.level` ne modifie pas `audit_payload` ni le calcul ephemerides ;
- `audit_payload.payload` reste le contrat `natal_structured_v13` courant ;
- `llm_payload` est en anglais, sans langue cible, ton ni consigne redactionnelle ;
- entree natal stricte : `date` + `time` + `timezone` + latitude/longitude
  (pas de deduction implicite de fuseau).

### Tests

- `tests/engine_contract_tests.rs` : contrats 4A/4B (schema, enveloppe, invariance
  `audit_payload`, goldens LLM et enveloppe rich). Liste complete des cas 4B dans
  la section **4B — Tests**.

Regeneration des goldens LLM :

```bash
cd astral_calculator
UPDATE_LLM_GOLDENS=1 cargo test --test engine_contract_tests write_llm_projection_goldens_when_env_set
```

### Sortie CLI (validation artefact 4A)

Par defaut, `cargo run --features swisseph-engine` appelle `calculate_natal_engine`
et ecrit une enveloppe `astro_engine_response_v1` (`output/astro_engine_response_*.json`
avec `--file`). Ce JSON contient `request_echo`, `calculation_result`, `audit_payload`
et `llm_payload`.

Variables utiles :

- `ASTRAL_PROJECTION_LEVEL` : `compact` | `standard` | `rich` | `expert`
- `ASTRAL_BIRTH_DATE` + `ASTRAL_BIRTH_TIME` + `ASTRAL_BIRTH_TIMEZONE` (entree stricte 4A)
- ou `ASTRAL_BIRTH_DATETIME_UTC` + `ASTRAL_BIRTH_TIMEZONE` (repli, timezone defaut `UTC`)
- `ASTRAL_OUTPUT_CONTRACT=engine` (defaut) ou `audit` pour forcer le payload v13 brut

Chemin legacy audit seul (scripts `verify_natal_v13_golden.ps1`) :

```powershell
cargo run --features swisseph-engine -- --audit-only
```

Verification enveloppe 4A :

```powershell
.\scripts\verify_engine_response_4a.ps1 -ProjectionLevel rich
.\scripts\verify_engine_response_4a.ps1 -ProjectionLevel compact
.\scripts\verify_engine_response_4a.ps1 -ProjectionLevel standard
```

Pour comparer les niveaux : `audit_payload` doit rester identique entre deux runs
qui ne changent que `ASTRAL_PROJECTION_LEVEL` ; seul `llm_payload` varie en richesse.

### Criteres d'acceptation 4A

1. Schemas `astro_engine_request_v1` et `astro_engine_response_v1` presents.
2. Le moteur accepte une requete JSON avec `calculation.type`, naissance,
   timezone, localisation et `projection.level` (natal seul pour l'instant).
3. La reponse contient toujours `audit_payload` (v13 brut) et `llm_payload`
   (projection epuree).
4. `projection.level` ne change pas le calcul brut.
5. `projection.level` ne change que la richesse de `llm_payload`.
6. `llm_payload` sans IDs techniques ni redondances id/code/name.
7. Pas de langue, ton ni consigne redactionnelle dans `llm_payload`.
8. `llm_payload.contract_version = "llm_projection_natal_v1"`.
9. Tests golden compact / standard / rich avec meme structure, contenus plus ou
   moins riches.

### Revue adversariale (correctifs 4A)

Findings traites dans le code :

- **Profil compact** : `ruler` ascendant et `relationship_network` desormais
  coupes quand `include_rulership_details = false` (avant : ruler encore present).
- **Scores** : `overall_score` / `strength_score` omis sauf profil `expert`
  (`include_scores`).
- **Limites effectives** : troncature `reasons`, `reading_order.focus`,
  `essential_dignities` (top N par force), `house_axes` avec libelles canoniques
  (`axis_labels` depuis `json_db`, pas `axis_code` brut).
- **Conditions** : deduplication + secte correcte (`Day/Night sect match`, pas
  toujours « Night »).
- **Profils DB** : `resolve_projection_profile` — repli seed uniquement si table
  absente ou profil inconnu en base, plus de `unwrap` masquant les erreurs DB.
- **Reference version** : `default_reference_version_id()` au lieu de `1` en dur.
- **Idempotence client** : `client_idempotency_key` dans `NatalChartInput` et
  document d'idempotence stable.
- **Validation** : `validate_request_early` avant les requetes SQL.
- **House system** : libelle `name` depuis la base, pas capitalisation du code.
- **Tests** : timezone Paris/UTC, regles compact, idempotence client, goldens
  regeneres.

## 4B — LLM projection quality hardening

Objectif : rendre `llm_payload` **exploitable par un futur service LLM** — propre,
stable, sans IDs techniques, sans redondances — sans modifier le calcul
astrologique, sans toucher a `audit_payload`, et sans appel LLM.

Contrat conserve : `llm_projection_natal_v1` (pas de bump v2). Les sections
top-level restent identiques entre `compact`, `standard`, `rich` et `expert` ;
seule la **richesse du contenu** change.

```text
audit_payload.payload  → natal_structured_v13 brut, technique, auditable
llm_payload            → llm_projection_natal_v1 epure, lisible, stable
```

### Perimetre strict

- pas de modification du pipeline `payload/` (calcul v13) ;
- pas de reranking des signaux ;
- pas de langue cible, ton, prompt ni `writing_guidance` dans `llm_payload` ;
- la projection ne recopie jamais le brut : elle **traduit** les faits techniques.

### Architecture code

| Fichier | Role |
|---------|------|
| `src/llm_projection/mod.rs` | Point d'entree, exports publics |
| `src/llm_projection/builder.rs` | Orchestration des sections |
| `src/llm_projection/dynamics.rs` | Aspects majeurs + phase lunaire |
| `src/llm_projection/clean_text.rs` | Humanisation, limites keywords, labels |
| `src/llm_projection/humanize.rs` | Re-export `clean_text` (compat) |
| `src/llm_projection/profiles.rs` | Profils seed + `merge_seed_limits` |
| `src/llm_projection/types.rs` | Structures serde de la projection |
| `src/llm_projection/axis_labels.rs` | Libelles d'axes depuis `json_db` |

Point d'entree : `build_llm_projection_natal_v1(payload, profile, ctx)`.

`build_dynamics` est appele **une seule fois** par build ; le resultat est
reutilise pour `dynamics`, `reading_order` (slot Main dynamic) et
`keywords.by_area.dynamics` (coherence garantie).

### Profils de projection (donnees canoniques)

Source : `json_db/astral_llm_projection_profiles.json` (table
`astral_llm_projection_profiles` en base, repli seed si table absente ou profil
inconnu).

`resolve_projection_profile` charge la base puis applique `merge_seed_limits` :
les champs `max_background_placements` et
`max_accidental_conditions_per_object` sont toujours alignes sur le seed (les
lignes DB anciennes peuvent ne pas porter ces colonnes).

| Niveau | keywords | supporting | background | aspects | axes | accidental | rulership | degres | scores |
|--------|----------|------------|------------|---------|------|------------|-----------|--------|--------|
| compact | 3 | 3 | 0 | 1 | 1 | non (0 lignes) | non | non | non |
| standard | 6 | 5 | 3 | 2 | 2 | oui (max 3 cond./objet) | oui | non | non |
| rich | 12 | 8 | 5 | 3 | 3 | oui (max 4) | oui | oui | non |
| expert | 20 | 10 | 8 | 5 | 3 | oui (max 6) | oui | oui | oui |

`projection_limits.effective_limits` expose aussi `max_background_placements` et
`max_accidental_conditions_per_object` pour transparence runtime.

**Reserve** : `max_core_placements` est dans le schema/profils mais non branche
sur `placements.primary` (vide par design : Soleil/Lune sont dans
`core_identity` uniquement).

### Mapping par section

#### `dynamics.major_aspects`

Selection (tous requis) :

```text
signal_key starts with "aspect:"
evidence.fact_type = "aspect"
aspect_context != null
aspect_family = "major"   (evidence ou aspect_context)
```

Tri par `priority_score` decroissant, troncature `max_aspects`.

Objet projete :

```json
{
  "aspect": "Jupiter opposition Uranus",
  "objects": ["Jupiter", "Uranus"],
  "quality": "Tension",
  "valence": "Polarizing",
  "orb_degrees": 0.76,
  "phase": "Separating",
  "keywords": ["growth", "freedom", "..."]
}
```

- `aspect` ← `signal.title`
- `objects` ← `evidence.source_object_name` + `target_object_name`
- `quality` ← `aspect_context.dynamic_quality` humanise
- `valence` ← `primary_valence` ou `intensity_modifier` humanise
- `orb_degrees` ← `evidence.orb_deg` arrondi 2 decimales (**pas** dans `aspect_context`)
- `phase` ← `evidence.phase_state` humanise
- `keywords` ← tags semantiques nettoyes + max **2** keywords signe par planete

Cas golden Paris 1990 (`rich`) : opposition Jupiter–Uranus presente avec
`quality = Tension`, `valence = Polarizing`, `orb_degrees ≈ 0.76`, `phase = Separating`.

#### `dominant_themes`

| Ancien (4A) | 4B |
|-------------|-----|
| `sign` / `strength` / `reasons` | `name` / `importance` / `supporting_factors` |
| `house` imbrique | `number` + `theme` |
| `object` | `name` |

`importance` : `Very high` / `High` / `Moderate` / `Low` (seuils 0.85 / 0.65 / 0.45).
`supporting_factors` : codes `reasons` du brut passes par `humanize_reason` (voir
table ci-dessous), dedupliques, limites par `max_keywords_per_item`.
`score` : uniquement si `include_scores` (profil `expert`).

#### `strengths`

- `essential_dignities[]` : toutes les dignites du payload (tri force), champs
  `object`, `dignity`, `sign`, `meaning` (plus `effect`).
- `accidental_conditions[]` : si `include_accidental_conditions` ; labels
  humanises, dedupliques (casse ignoree), plafond
  `max_accidental_conditions_per_object` ; `overall_score` seulement en `expert`.

#### `relationship_network`

Present si `include_rulership_details` (standard+). Forme epuree :

- `ascendant_ruler` : `ascendant_sign`, `traditional_ruler`, `modern_ruler`,
  `main_ruler_placement` (noms planetes depuis positions, pas codes bruts).
- `midheaven_ruler` : `midheaven_sign`, `ruler`, `ruler_placement`.
- `final_dispositors[]` : `{ object, source_objects[] }`.
- `mutual_receptions[]` : `{ objects[], source_objects[] }`.

Exclus de la projection : `context_key`, `ruler_sources`, `astral_system_id`,
`dispositor_signal_key`, etc.

#### `house_axes`

Libelle d'axe via `axis_labels` (seed `astral_house_axis_definitions.json` ou
refs runtime). Champs : `axis`, `houses[]`, `balance`, `importance`, `summary`,
`supporting_factors` (raisons humanisees, limite `max_keywords_per_item`).

#### `reading_order`

Sections lisibles (plus de `slot` / `primary_signal_keys` dans la sortie) :

| Slot moteur | Section LLM |
|-------------|-------------|
| `core_identity` | Core identity |
| `dominant_cluster` | Dominant theme |
| `main_tension_or_support` | Main dynamic |
| `expression_style` | Expression style |
| `background_factors` | Background factors |

`focus` : titres de signaux ou synthese (ex. « Capricorn emphasis », « Jupiter
opposition Uranus » depuis le premier `major_aspect`), jamais de `signal_key`.

#### `placements`

- `primary` : vide (Soleil/Lune exclus — deja dans `core_identity`).
- `supporting` puis `background` : autres planetes mobiles, triees par priorite
  metier, limites `max_supporting_placements` / `max_background_placements`.
- `conditions` : humanisees, plafonnees comme les accidentelles ; mouvement
  via `humanize_motion_label` (`Direct` → `Direct motion`, etc.).
- `longitude_deg` : si `include_degrees` (`rich`, `expert`).

#### `keywords`

- `main` : deduplication, limite `max_keywords_per_item * 2`.
- `by_area` : cles lisibles (`identity`, `resources`, `roots`, …) ;
  sous-bloc `dynamics` alimente depuis les aspects deja calcules.
- Termes techniques (`cadent`, `sect`, …) filtres sauf niveau `expert`
  (**pas** lie a `include_scores`).

### Humanisation (`clean_text.rs`)

**Raisons dominantes** (extrait) :

| Code brut | Libelle LLM |
|-----------|-------------|
| `sign_house_cluster` | Several chart factors are concentrated in the same sign and house |
| `saturn_domicile` | Saturn in domicile |
| `strong_aspect_participant` | Involved in a strong major aspect |
| `accidental_context` | Reinforced or modified by accidental conditions |
| `cross_axis_aspect` | A major aspect connects both sides of this house axis |
| `sun_luminary_in_house` | The Sun highlights this house |
| `rulership_context` | Supported by rulership links |

**Conditions accidentelles** (extrait) :

| Code | Libelle |
|------|---------|
| `cadent_house` | Cadent house |
| `retrograde_motion` | Retrograde motion |
| `near_ascendant` | Close to the Ascendant |
| `sect_affinity_mismatch` | Sect mismatch: does not match the chart's day/night sect |
| `sect_affinity_variable_unresolved` | Variable sect affinity |

### Cles interdites dans `llm_payload`

La projection ne doit pas contenir (test `assert_no_technical_ids`) :

`signal_key`, `*_id`, `*_code`, `source_weight`, `priority_score`,
`confidence_score`, `aggregation_group`, `evidence`, `chart_object_id`,
`reference_version_id`, `product_code`, `context_key`, `ruler_sources`,
`axis_code`, `primary_signal_keys`, `slot`, etc.

Pas de `target_language`, `"tone"`, `prompt`, `writing_guidance` dans le JSON
serialise.

### Tests (`tests/engine_contract_tests.rs`)

Structure et schema :

- `llm_projection_levels_share_identical_structure`
- `llm_projection_golden_compact_standard_rich`
- `engine_response_envelope_shape_from_v13_golden`
- `audit_payload_identical_across_projection_levels_in_envelope`

Aspects :

- `llm_projection_includes_active_major_aspect`
- `llm_projection_maps_jupiter_uranus_opposition`

Humanisation et dedup :

- `llm_projection_humanizes_dominant_theme_reasons`
- `llm_projection_humanizes_accidental_conditions`
- `llm_projection_reading_order_has_no_signal_keys`
- `llm_projection_placements_exclude_core_luminaries`
- `llm_projection_accidental_conditions_are_deduplicated`

Niveaux :

- `non_expert_does_not_include_scores` / `expert_may_include_scores`
- `compact_has_fewer_keywords_than_rich` / `compact_has_fewer_placements_than_rich`
- `compact_has_zero_background_placements`

### Goldens

- `tests/golden/llm_projection_natal_v1_paris_1990_{compact,standard,rich}.json`
- `tests/golden/astro_engine_response_v1_paris_1990_rich.json` (enveloppe complete ;
  construit depuis le golden v13 en test, pas un run moteur DB complet)

Regeneration :

```powershell
cd astral_calculator
$env:UPDATE_LLM_GOLDENS = "1"
$env:UPDATE_ENGINE_RESPONSE_GOLDEN = "1"
cargo test --test engine_contract_tests write_
```

Validation locale :

```powershell
cd astral_calculator
cargo test --test engine_contract_tests
cargo clippy --features swisseph-engine -- -D warnings
```

### Criteres d'acceptation 4B

1. `llm_payload.dynamics.major_aspects` contient l'opposition Jupiter–Uranus en
   golden Paris 1990 (`rich`).
2. Aucun champ technique interdit dans `llm_payload`.
3. Raisons et conditions humanisees (pas de codes `snake_case` residuels dans les
   blocs publics).
4. `reading_order` sans cles de signaux.
5. `relationship_network` sans champs rulership techniques.
6. Meme structure JSON pour tous les niveaux ; richesse variable seulement.
7. `audit_payload` identique entre niveaux pour une meme entree.
8. `cargo test`, `cargo test --features swisseph-engine`, clippy `-D warnings`,
   goldens LLM et enveloppe rich passent.

### Revue adversariale — synthese des correctifs (4A + 4B)

**4A (enveloppe)** : profil compact sans rulership ; scores reserves a `expert` ;
limites effectives ; secte jour/nuit ; validation early ; alignement CLI engine/audit.

**4B (qualite projection)** :

| Finding | Correctif |
|---------|-----------|
| `major_aspects` vide (`orb` cherche dans `aspect_context`) | `orb_degrees` depuis `evidence.orb_deg` |
| Triple calcul `build_dynamics` | Un seul appel, partage reading_order/keywords |
| Soleil/Lune dupliques dans `placements` | Exclus de `placements` (present dans `core_identity`) |
| Keywords d'aspect = dump signe (12+ tags) | Max 2 keywords objet + tags semantiques filtres |
| Limite axes en dur (`8`) | `profile.max_keywords_per_item` |
| `essential_dignities` plafonne par `max_dominant_objects` | Toutes les dignites du payload |
| Conditions non dedupliquees | `push_unique` insensible a la casse |
| `"Direct"` brut dans conditions | `humanize_motion_label` |
| Rulers en `title_case` de code | Noms depuis `object_names` / positions |
| Profil DB sans colonnes background | `merge_seed_limits` depuis seed |
| Keywords techniques lies a `include_scores` | Filtre reserve au niveau `expert` |
| `effective_limits` incomplets | `max_background_placements`, `max_accidental_conditions_per_object` |

### 4B.1 — Final public wording cleanup (implemente)

Micro-passe de polish sur les textes publics de `llm_payload` :

| Correction | Implementation |
|------------|----------------|
| `shared_resources` dans `house_axes.summary` | `humanize_axis_summary` : parentheses remplacees par le libelle maison (`Transformation`, `Resources`, …) depuis `house_ref_from_payload` ; repli `humanize_residual_snake_case` |
| `supporting_factors` mecaniques (`ascendant angle in house`, `identity theme`, …) | Extensions `humanize_reason` : `ascendant_angle_in_house`, `ic_angle_in_house`, `*_theme`, etc. |
| `Direct motion` redondant dans `conditions` | `is_unremarkable_motion_condition` : pas de doublon avec `motion` ; seuls etats remarquables (retrograde, secte, maison, horizon, angles) |

Tests ajoutes :

- `llm_projection_axis_summary_has_no_snake_case_themes`
- `llm_projection_humanizes_axis_supporting_factors`
- `llm_projection_conditions_exclude_redundant_direct_motion`

**4B est close** apres cette passe. Suite : brancher le service LLM aval sur `llm_payload`
(sans `audit_payload` sauf mode debug).

Point non bloquant (hors scope 4B.1) : `keywords.by_area` utilise encore des
cles internes en snake_case (ex. `shared_resources`). Ce ne sont pas des phrases
publiques ; acceptable pour le contrat actuel. Si la regle devient « zero
snake_case dans tout `llm_payload`, y compris les cles », migrer `by_area` vers
un tableau `{ "area": "Shared resources", "keywords": [...] }` (changement de
schema, a planifier en 4C ou avant branchement LLM).

Reserve : `max_core_placements` non branche ; goldens enveloppe `compact`/`standard`
optionnels (rich + 3 LLM de projection).

### Revue adversariale CLI / env (correctifs)

Findings traites apres branchement `calculate_natal_engine` par defaut :

- **Divergence engine vs audit** : les cles `ASTRAL_*_REFERENCE_SYSTEM` /
  `ASTRAL_HOUSE_SYSTEM` (prioritaires) et les `*_ID` sont resolus depuis le
  seed `json_db` pour les deux chemins ; le mode `--audit-only` n'ignore plus
  les cles string.
- **Naissance partielle** : `ASTRAL_BIRTH_DATE` + `ASTRAL_BIRTH_TIME` sans
  `ASTRAL_BIRTH_TIMEZONE` → erreur explicite (plus de repli silencieux sur UTC).
- **Flags CLI** : `--engine` et `--audit-only` ensemble → erreur.
- **Idempotence** : `ASTRAL_IDEMPOTENCY_KEY` vide filtree (engine + audit).
- **Projection** : `ASTRAL_PROJECTION_LEVEL` validee a la construction de la
  requete engine.
- **`.env.example`** : variables 4A, cles metier et triplet date/heure/fuseau.
- **Test structure** : `engine_envelope_is_not_flat_v13_payload` (pas de
  `product_code` a la racine).

Reste connu :

- Golden enveloppe `astro_engine_response_v1_paris_1990_rich.json` construit
  hors DB a partir du golden v13 (test de structure, pas run moteur complet).
- `verify_engine_response_4a.ps1` verifie les cles, pas le JSON Schema complet.
- `ASTRAL_BIRTH_DATETIME_UTC` seul reste un repli legacy ; preferer le triplet
  local pour aligner engine et audit.

### Criteres d'acceptation 3F

1. PostgreSQL : pour `major`, `expected_aspect_count = 5` et
   `max_default_orb_deg = 15` ; autant de lignes `astral_aspects` avec
   `family = 'major'`, chacune avec `default_orb_deg` dans `(0, 15]` et `angle`
   dans `[0, 180]`.
2. `validate_aspect_definitions` refuse tout ecart (effectif vs famille, coherence
   du `max_default_orb_deg` sur chaque ligne, integrite des lignes, orbe,
   doublon d'`id`, profil produit invalide en sanity check).
3. `detect_aspects` / `canonical_aspect_orb_deg` utilisent `default_orb_deg` et
   le plafond `max_default_orb_deg` porte par chaque definition (JOIN famille),
   sans repli `default_major_orb_deg`.
4. `EphemerisEngine::calculate_natal` n'a pas de parametre `default_major_orb_deg`.
5. `cargo test`, `cargo test --features swisseph-engine`,
   `cargo clippy --features swisseph-engine -- -D warnings`, et
   `scripts/verify_natal_v13_golden.ps1` passent.
6. `cargo run --features swisseph-engine` ne echoue plus sur colonne ou orbe
   majeur manquant apres patch ou import.

## 3G - Known limitations cleanup and LLM readiness boundary

Passe documentaire et de cadrage (pas d'implementation moteur majeure). Objectif :
rendre la section **Limites connues** impossible a mal interpreter avant de brancher
un service LLM sur le payload `natal_structured_v13`.

### Perimetre

- reclassification de chaque reserve historique en `assumed_v13`, `llm_boundary`,
  `future_story` ou `deprecated` ;
- clarification explicite des champs `summary`, `interpretive_hint` et
  `reading_plan` comme aides moteur, non comme sortie redactionnelle ;
- rappel que `product_code = "basic"` est une cle legacy de routage ;
- liste des futures stories avec identifiants courts (table `future_story`).

### Hors perimetre 3G

- implementation des stories du backlog (dignites mineures, combustion, patterns, etc.) ;
- nouveau contrat JSON ou version `natal_structured_v14` ;
- module LLM, traduction ou persistance de sorties redigees (deja hors moteur).

### Criteres d'acceptation 3G

1. Chaque limite connue est etiquetee `assumed_v13`, `llm_boundary`, `future_story`
   ou `deprecated` ; aucune puce vague ne subsiste dans **Limites connues**.
2. `summary`, `interpretive_hint` et `reading_plan` sont decrits comme aides
   moteur dans **Limites connues**, **Champs semantiques 1B** et **Plan de lecture**.
3. `product_code = "basic"` est explicitement legacy ; la profondeur est renvoyee
   vers `chart_context.payload_contract` (deja en tete de document et en
   `llm_boundary`).
4. Les futures stories portent un nom court stable (table `future_story`).
5. Rien dans **Limites connues** ne laisse croire que le moteur produit une
   redaction finale ou des textes prets a l'affichage.

## 3D - Lunar phase context

L'etape 3D a porte le contrat a `natal_structured_v12` avec un nouveau bloc top-level
`lunar_phase_context`. Ce bloc qualifie la phase lunaire natale comme relation
cyclique Soleil-Lune. Il reste dans le perimetre moteur: pas de signal actif
`lunar_phase:*`, pas de nouveau slot `reading_plan`, et pas de consigne LLM.

Les phases viennent de la table canonique
`astral_lunar_phase_definitions`, ajoutee dans
`json_db/astral_lunar_phase_definitions.json`. Le runtime valide que la table
active contient huit phases structurellement coherentes: codes uniques, familles
de cycle valides, degres dans `[0, 360)`, intervalles de 45 degres, ancres
exactes incluses dans leurs intervalles et couverture circulaire continue de
360 degres avant de construire le payload.

Le calcul expose:

- `sun_moon_angle_deg = normalize_360(moon_longitude_deg - sun_longitude_deg)`;
- selection de la phase dont l'intervalle contient cet angle, y compris
  l'intervalle circulaire `new_moon` autour de 0 degre;
- `distance_to_exact_phase_deg` comme distance circulaire a l'ancre exacte;
- `phase_progress_ratio` comme progression dans l'intervalle de phase;
- `related_signal_keys` limite aux signaux actifs `object_position:sun` et
  `object_position:moon`;
- `related_reading_slots = ["core_identity"]` quand ce slot existe.

Le builder marque le payload en `natal_structured_v12` uniquement quand le bloc
`lunar_phase_context` a ete construit depuis les references lunaires injectees
et que les references accidentelles ou secte ne sont pas injectees (sinon v13).
Les chemins de construction historiques sans ces references restent en
`natal_structured_v11` et n'emettent pas de champ `lunar_phase_context` nul.

La validation runtime refuse desormais les payloads v11 et v12 sans accidentel
comme obsoletes lorsque le service charge les references 3E, et
verifie que le bloc existe, que l'angle Soleil-Lune est recalcule avec une
tolerance de 0.01 degre, que l'angle tombe dans l'intervalle du `phase_code`,
que la progression est bornee entre 0 et 1, que les sources referencent des
signaux actifs, et que les tags `lunar_phase` et `sun_moon_cycle` sont presents.

Les artefacts ajoutes sont:

- `astral_calculator/src/features/payload/lunar_phase.rs`;
- `astral_calculator/src/runtime/payload_freshness/lunar_phase.rs`;
- schema historique `natal_structured_v12` retire du depot lors de la
  centralisation des contrats calculateur ;
- `tests/golden/natal_payload_v12_paris_1990.json`;
- `scripts/verify_natal_v12_golden.ps1`;
- tests de non-regression dans `tests/payload_tests.rs`,
  `tests/runtime_tests.rs` et `tests/contract_basic_v8_tests.rs`.

## astral_llm — Gateway LLM (2026-06-03)

Service hexagonal Rust expose via Axum, independant du moteur `astral_calculator`.

### Entites

| Entite | Role |
|---|---|
| `GenerateReadingRequest` | Contrat d'entree versionne (astro_result, profil, engine, contract) |
| `NatalReadingResponse` | Contrat de sortie `natal_reading_v1` (summary, chapters, legal, quality) |
| `SafetyPolicy` | Regles obligatoires + merge product/override |
| `ProviderCapabilities` | Abstraction par capacites (JSON strict, reasoning, streaming…) |
| `llm_generation_runs` | Audit PostgreSQL (hashes, latence, provider, status) |

### Tables PostgreSQL

- `llm_generation_runs` — metadonnees d'execution
- `llm_generation_payloads` — payloads sanitises (FK run_id)

Script : `astral_llm/crates/astral_llm_infra/sql/llm_generation_runs.sql`

### Prompts versionnes

- `astral_llm/prompts/natal_prompter/v1/` — prompts communs ; profils `natal_light` / `natal_basic` / `natal_premium` en JSON (`config/natal_interpretation_profiles/`, table `llm_interpretation_profiles`)
- Ops profils : `scripts/manage_natal_interpretation_profiles.ps1`

### Tests

- `tests/astral_llm_tests.rs` — integration FakeProvider (single_pass, chapter_orchestrated, safety)
- `tests/astral_llm_evidence_planner_tests.rs` — pool, packs, exclusions core inter-chapitres
- `tests/astral_llm_evidence_coherence_tests.rs` — coherence pack / corps / astro_basis
- `tests/astral_llm_astro_basis_tests.rs` — Premium minimal vs golden riche
- Tests unitaires dans les crates application et providers

### Premium — Interpretive Evidence Planner — **CHANTIER CLOS** (2026-06-04)

**Statut produit** : **Premium interpretatif riche OpenAI — VALIDÉ PRODUIT**. E2E certification V1 (2026-06-05) : run `744fccda` (~33 s, 6 steps `generated`, `gpt-5-mini` + `gpt-5-nano`).

**Statut fige V1** : OpenAI V1 prod **clos** ; Evidence Planner **clos** ; Benchmark OpenAI **clos** (`gpt-5-mini` + `gpt-5-nano`). Certification multi-provider (Mistral / Anthropic) **reportee**. Prochain travail produit : enrichissement evidence + affinage style — voir `Astral_llm_implementation.md`.

**Modeles Premium** : `chapter_models` du profil `natal_premium` (+ `config/llm_product_models.conf` pour defaut produit `natal_prompter`). Valeurs courantes : chapitres `gpt-5-mini`, summary `gpt-5-nano`.

Couche entre `AstroPayloadNormalizer` et `PromptCompiler` pour le profil `natal_premium` (`product_code=natal_prompter`, code :
`astral_llm/crates/astral_llm_application`, tests racine `tests/astral_llm_*`).

#### Donnees entree (payload / calculateur)

- Tables canoniques : `astral_llm/crates/astral_llm_infra/sql/llm_evidence_canonical.sql` (miroir bootstrap `evidence_canonical.rs` si DB vide).
- **`rulership_context` → faits `house_ruler`** (`astro_fact_extractor.rs`) :
  `ascendant_ruler`, `mc_ruler`, `descendant_ruler` (si present), `dominant_house_rulers`.
  Chaque fait angle porte `source_house_number` (1 / 7 / 10 / 4) pour matcher les
  `llm_evidence_requirements` par maison (`evidence_fact_parse::house_number_from_fact`).
- Payload E2E : `request-premium-rich.json` et golden `tests/golden/natal_payload_v13_paris_1990.json`
  incluent `descendant_ruler` (Descendant Taureau → Vénus maison 3).

#### Planner (`ChapterEvidencePlanner`)

- `InterpretiveEvidence` : `semantic_fact_key`, `sign_code` ; signaux `object_position:*`
  alignes sur `placement:*` via `compute_semantic_fact_key`.
- Slots : `llm_chapter_evidence_slots` — ex. `relationships` / `house_ruler` / objet
  **`descendant`** (plus maison 7 seule) ; `career` / `house_ruler` / objet `mc`.
- **`PriorChapterUsage`** : `avoid_repeating` = cles semantiques des cores precedents +
  aspects/dignites deja vus (tous tiers) ; overlap inter-chapitres sur `semantic_fact_key`.
- **`chapter_excludes_candidate`** : pas de Soleil dans le pack `identity` ; pas de
  `ruler:angle:mc:*` dans le pack `relationships` (`chapter_evidence_planner.rs`).
- **`inject_blocking_requirements`** : `career_ruler_10`, `relationships_ruler_7`, etc.
- Identity : cores ascendant + mars (pas de soleil) ; test `identity_pack_excludes_sun`.

#### Prompt et post-traitement chapitre

- Bloc `chapter_evidence_pack` (CORE / SUPPORTING / NUANCE), libelles i18n
  (`to_chapter_evidence_pack_block`, `AstroLabelHumanizer`) — faits `ruler:angle:mc:*`,
  `ruler:angle:descendant:*`, `ruler:dominant_house:house_N:*` → ex. FR
  « Maître du Milieu du Ciel : Soleil » (plus de `Maitre (mc) : sun` dans le pack prompt).
- **Soft cap supporting** : meme `semantic_fact_key` en supporting limitee a
  `max_supporting_semantic_chapters` (defaut **3**) sur les chapitres precedents ;
  exemption si le fait est requis par un `llm_evidence_requirements` bloquant
  `house_ruler` du chapitre (`supporting_cap_exempt_for_chapter`).
- **`ChapterWritingGuidance`** : 4 paragraphes, anti-trigrammes, liste obligatoire des
  `fact_id` (core + supporting) pour `astro_basis`, connecteurs generiques deconseilles
  en paragraphes 2–4.
- Ordre post-LLM chapitre : `AstroBasisRoleNormalizer` → **`ChapterEvidenceBasisEnricher`**
  → `AstroBasisRoleNormalizer` → `AstroLabelHumanizer` → `AstroBasisValidator` →
  **`ChapterEvidenceCoherence`**.
- **Enrichisseur** (`chapter_evidence_basis_enricher.rs`) : complete les **CORE** manquants
  pour tous les chapitres ; complete aussi les **SUPPORTING** manquants sauf `identity`
  (evite `repair_evidence` LLM quand seuls des `fact_id` manquent dans `astro_basis`).
- **`ChapterEvidenceCoherence`** : repair LLM `repair_evidence` si orphelins dans le
  `body` ou incoherence non couverte par l'enrichisseur.

#### Qualite lecture (apres tous les chapitres)

- **`ReadingOpeningDiversityValidator`** (`text_trigrams.rs`) : doublons d'amorces chapitre
  (5 mots) et paragraphe (4 mots) ; connecteurs generiques FR (`par ailleurs`, `en synthèse`, …)
  **ignores** en cross-chapitre (`is_generic_paragraph_opening`).
- **`repair_opening_duplicates`** : jusqu'a 6 tours, tous les chapitres en violation
  (`chapter_orchestrator.rs`, attempt `repair_opening`).
- Erreurs : `PREMIUM_EVIDENCE_DIVERSITY_FAILED`, `ASTRO_BASIS_INVALID`, `READING_QUALITY_FAILED`.

#### Tests et E2E

- `tests/astral_llm_evidence_planner_tests.rs` : pool, packs,
  `identity_pack_excludes_sun`, `relationships_pack_prefers_descendant_ruler_not_mc`,
  `prompt_pack_humanizes_ruler_labels_in_french`, `sun_supporting_semantic_key_capped_at_three_chapters`, …
- `tests/astral_llm_evidence_coherence_tests.rs`, `tests/astral_llm_astro_basis_tests.rs`
- `cargo test -p astral_llm_application` (enrichisseur, trigrams, coherence unitaires)
- E2E : `scripts/generate_premium_reading_e2e.ps1` — profil cible ~40–50 s, **6 steps
  `generated`** (aucun `repair_evidence` / `repair_opening` si enrichisseur + prompts OK)
- Prompts traces : `output/logs/prompts/{run_id}/*.txt` (`ASTRAL_LLM_PROMPT_LOG_DIR`)

**Limites editoriales acceptees en prod** : amorces parfois artificielles (« En développant… », « En prenant en compte… ») ; prose parfois scolaire du fait de la densite des consignes chapitre — a traiter en optimisation style, pas en reouverture planner.

Detail pipeline, roadmap optimisation : `Astral_llm_implementation.md`.

### i18n reponse LLM (2026-06-04)

- Tables : `llm_writing_locales`, `llm_astro_basis_roles`, `llm_aspect_type_labels` (`llm_i18n_canonical.sql`)
- Prompt : `WritingLanguageDirective` (fr/en/es/de) ; bloc ASTRO DATA : libelles humanises (signes, aspects, dignites) selon `user_language`
- Post-LLM : `AstroLabelHumanizer`, `AstroBasisRoleNormalizer` (2 passages autour de l'enrichisseur)
- Extracteur : `extract_signal` conserve le bloc `evidence` dans `NormalizedAstroFact.value`
- Tests : `tests/astral_llm_i18n_tests.rs`, `tests/astral_llm_evidence_coherence_tests.rs`

Documentation detaillee : `Astral_llm_implementation.md`.

## API HTTP calculateur + Docker Compose (2026-06-05)

### Crate `astral_calculator_http`

- Binaire : `cargo run -p astral_calculator_http` (port **8080** par defaut).
- Endpoints : `/health/live`, `/health/ready` (503 + `error_response_v1` si non pret),
  `/v1/contracts`, `/v1/schemas/{version}`, `/v1/reference/status`,
  `/v1/calculations/validate`, `/v1/calculations/natal`, `/openapi.yaml`.
- Contrats publics : repertoire [`contracts/`](contracts/) (schemas + OpenAPI + exemples).
- Test coherence schemas : `cargo test -p astral_llm_api --test contracts_publish_tests`.
- Test API : `cargo test -p astral_calculator_http --test astral_calculator_http_tests`.

### Docker Compose local

```powershell
docker compose up -d --build
.\scripts\docker_bootstrap.ps1
.\scripts\docker_compose_smoke.ps1
```

- Reseau : `astral_net` — `http://astral_calculator_http:8080`, `http://astral_llm_api:8081`.
- PostgreSQL interne (`expose: 5432`) ; port hote optionnel via `docker-compose.dev-db-port.yml`.
- Ephemerides : volume `./ephe:/app/ephe:ro` (non bakees dans l'image).
- Profils Compose : `calculator`, `llm`, `full` ; `postgres` sans profil.

---

## Natal simplifié (v2.4)

Moteur : `astral_calculator/src/features/simplified/` — résolution `input_precision`, fenêtre d'incertitude, fiabilité faits, payload `natal_simplified_structured_v1`.

### Tables canoniques (`json_db/` → Postgres)

| Table | Rôle |
|-------|------|
| `astral_calculation_scopes` | `stable_birth_date_profile`, `planetary_positions`, `angular_chart`, `full_natal` |
| `astral_birth_input_precision_levels` | 6 niveaux V1 dont `date_with_location_and_timezone_without_time` |
| `astral_simplified_calculation_policies` | `uncertainty_sampling_minutes = 60`, orb cusp UX |
| `astral_simplified_limitation_codes` | causes (`birth_time_missing`, …) |
| `astral_fact_reliability_levels` | stable / ambiguous / reference_based / … |

Repository : `load_simplified_catalog()` dans `infra/db/simplified_catalog_repository.rs`.

### Algorithme fenêtre (CS-004 / CS-005)

1. Date seule ou lieu sans timezone → fenêtre UTC mondiale ~50h (UTC-12 … UTC+14 autour de la date).
2. Date + timezone sans heure → journée civile locale 24h.
3. Date + heure + timezone → instant déclaré.
4. Échantillons : `start_utc`, `end_utc`, puis pas `uncertainty_sampling_minutes` (60 en seed).
5. Signes collectés dans l'ordre d'observation, dédupliqués ; 1 signe → stable, 2+ → ambiguous.
6. `cusp_warning_orb_deg` : alerte UX seulement, n'affecte pas stable/ambiguous.

### Endpoints

- `POST /v1/calculations/natal/simplified` — contrats `astro_simplified_natal_*`
- `POST /v1/readings/natal/simplified` — route sync historique retiree du runtime courant

### Champs `llm_payload` (calculateur → LLM)

| Champ | Rôle |
|-------|------|
| `allowed_fact_codes` | Affirmations rédactionnelles autorisées (`mercury.sign`) |
| `allowed_astro_basis_fact_ids` | IDs autorisés pour `astro_basis.fact_id` (`placement:mercury`) |
| `blocked_interpretation_fact_codes` | Faits ambigus — pas d'affirmation interprétative |
| `excluded_feature_codes` | Non calculé (scope / limitations) |
| `profile_excluded_feature_codes` | Calculé mais exclu du profil `natal_simplified` — source canonique : table `astral_simplified_profile_feature_exclusions` (seed `json_db/`, loader `load_profile_feature_exclusions`) |
| `allowed_limitation_mentions` | Limitations mentionnables en UX |
| `forbidden_interpretation_topics` | Agrégat documentaire (prompt interne) ; `forbidden_topics` reste un alias déprécié en sortie |

Implémentation : `astral_calculator/src/features/simplified/payload.rs` (`build_llm_controls`), exclusions profil via `SimplifiedCatalog::profile_feature_exclusions_for` (DB, pas de constante Rust).

### Données canoniques exclusions profil (F-07)

Table **`astral_simplified_profile_feature_exclusions`** : `profile_code`, `computed_scope_code` (nullable = exclusion globale profil), `feature_code`, `exclusion_kind`, `sort_order`. Seed V1 : 4 lignes `natal_simplified` / `profile_interpretation_excluded`. Import : `python scripts/import_json_db_to_postgres.py`.

Distinct de **`astral_simplified_calculation_policies`** (fenêtre d'incertitude, échantillonnage) : les exclusions sont une règle **profil d'interprétation**, pas une policy de calcul.

Pipeline `single_pass` durci (`single_pass_hardening.rs`) :

1. Génération LLM (+ retry si violation script-only, max = `quality.max_script_repair_attempts` du profil DB)
2. Post-traitement serveur (`simplified_reading_postprocess.rs`) : disclaimer canonique, typographie FR (`french_typography.rs`), rôles interpretatifs normalisés, summary compact (1–2 phrases, sans `…`), sanitisation script
3. Fallback body déterministe si script persiste (`ambiguous_core_identity` / `identity`)
4. Parse + `normalize_chapter_astro_basis_fact_ids` + `AstroBasisValidator`
5. `simplified_reading_guard` — whitelist astro_basis, affirmations FR, profil ASC/maisons
6. `SafetyGuard` — inclut `reading_script_guard`
7. `ReadingQualityValidator` — non bloquant (`blocking_gate: false`)

Profil `natal_simplified` : `quality.max_script_repair_attempts: 2` (1 retry) dans `config/natal_interpretation_profiles/natal_simplified.json` → table `llm_interpretation_profiles`.

Recette courante : `test_natal_simplified_calculator.ps1` pour le calculateur et `test_integration_jobs_e2e.ps1` pour l'orchestration async V1 `natal_simplified`.

Autres modules :

- `simplified_reading.rs` — validation entrée orchestration, scrub payload prompt (faits bloqués, compteurs angular)
- `french_typography.rs` — restauration élisions FR (`l impression` → `l'impression`)
- `reading_script_guard.rs` — détection + `sanitize_text_for_french_script`

Note : ~~constante Rust `PROFILE_INTERPRETATION_EXCLUDED`~~ **F-07 closed** — table `astral_simplified_profile_feature_exclusions` (REV-013).

### Tests et E2E

| Commande | Périmètre |
|----------|-----------|
| `cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests` | Moteur calculateur |
| `cargo test -p astral_calculator_http --test astral_calculator_http_tests` | Route HTTP calculateur |
| `cargo test -p astral_llm_api --test astral_llm_simplified_reading_tests` | Prompt, routing, golden |
| `cargo test -p astral_llm_application reading_script_guard` | Sanitisation + détection script |
| `cargo test -p astral_llm_application french_typography` | Élisions FR |
| `cargo test -p astral_llm_application simplified_reading_postprocess` | Summary compact + fallback body |
| `.\scripts\test_natal_simplified_calculator.ps1` | **12** calculateur (7 positifs + 5 négatifs **422**) |
| `.\scripts\test_integration_jobs_e2e.ps1` | Orchestration async V1 `natal_simplified` |
| `.\scripts\test_natal_from_birth_e2e.ps1` | Orchestration async V1 `natal_basic` |

Golden : `tests/golden/simplified_natal_calculation_stable_1990-06-15.json`, `tests/golden/simplified_natal_calculation_equinox_1990-03-21.json`.

Guide débutant pas à pas : [`docs/GUIDE_DEBUTANT_DOCKER.md`](GUIDE_DEBUTANT_DOCKER.md) §9 (tutoriel natal simplifié).

---

## API d'intégration externe (V1)

Orchestration async pour applications tierces via `astral_llm_api` + worker dédié.

### Tables

| Table | Rôle |
|-------|------|
| `llm_integration_services` | Catalogue services (`availability`, `payload_contract`, `supports_*`) |
| `llm_jobs` | Jobs async (`run_id` public, FK optionnelle `generation_run_id` → `llm_generation_runs`) |

Seed : `json_db/llm_integration_services.json`. Import : `python scripts/import_json_db_to_postgres.py` puis `.\scripts\manage_integration_services.ps1 -Submit`.

Durcissement Docker/import :

- `scripts/import_json_db_to_postgres.py` accepte les FK vers
  `llm_interpretation_profiles`, table runtime migrée par `astral_llm_api` /
  `astral_llm_worker` et donc absente de `json_db`.
- `scripts/manage_integration_services.ps1 -Submit` rend le schéma catalogue
  idempotent quand la table a été créée par l'import JSON : ajout de
  `updated_at`, index `availability`, et contrainte primaire/unique
  `service_code` si absente.
- Les images `astral_llm_api` et `astral_llm_worker` copient tout `contracts/`
  et définissent `WORKDIR /app`, car les validateurs chargent aussi les
  contrats calculateur via chemins relatifs (`contracts/calculator/...`).
- Le smoke `scripts/test_integration_jobs_e2e.ps1` charge `.env`, envoie les
  headers `Authorization` / `X-API-Key`, vérifie `contracts.payload`, attend
  jusqu'à 300 s, et couvre le replay idempotent cross-service en `409`.
- `scripts/docker_update_integration_stack.ps1` automatise le cycle complet :
  `docker compose up -d --build`, import `json_db`, soumission catalogue,
  **sync LLM** (`config/natal_interpretation_profiles/*.json` +
  `config/llm_product_models.conf` via `scripts/lib/sync_llm_catalog.ps1`),
  restart LLM API/worker, readiness HTTP, catalogue public et smoke jobs E2E.
  Options utiles : `-SkipBuild`, `-SkipImport`, `-SkipLlmSync`,
  `-SkipCatalogueSubmit`, `-SkipSmoke`, `-RunRustChecks`. Avec `-SkipBuild`, le
  demarrage passe par `docker compose up -d --no-build` pour eviter un warning
  Compose parasite.

### Endpoints

- `GET /v1/services`, `GET /v1/services/{code}/contract`
- `POST /v1/jobs` (header `Idempotency-Key`, statut initial **`queued`**)
- `GET /v1/jobs/{run_id}`

Contrat : [`docs/integration_api_contract.md`](integration_api_contract.md).

`POST /v1/jobs` refuse un service `active` / `beta` sans orchestrateur V1 avant
persistance (`501 SERVICE_NOT_IMPLEMENTED`). Le replay idempotent est
tenant-wide mais limité au même fingerprint `api_key_id` ; une autre clé API du
même tenant reçoit `409 IDEMPOTENCY_CONFLICT`.
Le précontrôle d'idempotence s'exécute avant la validation détaillée du payload
si la clé existe déjà, afin de ne pas masquer un conflit par un `422` de schéma
d'un autre service.

### Code Rust

| Module | Crate | Rôle |
|--------|-------|------|
| `integration_routes.rs` | `astral_llm_api` | Routes HTTP catalogue + jobs |
| `integration_job_validator.rs` | `astral_llm_application` | Enveloppe → payload → gate from_payload |
| `integration_job_executor.rs` | `astral_llm_application` | simplified / full natal / from_payload |
| `engine_reading.rs` | `astral_llm_application` | Mapping moteur → `generate_reading_request_v1` |
| `job_persistence.rs` | `astral_llm_infra` | Persistance + idempotence tenant-wide |
| `canonical_json_hash.rs` | `astral_llm_infra` | Hash SHA-256 JSON canonique |
| `mercure_publisher.rs` | `astral_llm_infra` | Notifications push optionnelles |
| `main.rs` | `astral_llm_worker` | Poll `llm_jobs` SKIP LOCKED |

### Rétention jobs

- `llm_jobs.expires_at` est calculé depuis `ASTRAL_LLM_IDEMPOTENCY_TTL_HOURS`
  en heures réelles (`min = 1h`), sans arrondi implicite en semaines.
- Les jobs terminaux expirés (`completed`, `failed`, `safety_rejected`,
  `cancelled`, `expired`) sont purgés physiquement par le worker et avant les
  accès HTTP jobs (`POST /v1/jobs`, `GET /v1/jobs/{run_id}`).
- Les jobs non terminaux expirés ne sont pas supprimés par cette purge ; ils
  restent gérés par la récupération `running` stale / file worker.
- `llm_jobs.generation_run_id` est un lien audit optionnel : le worker ne le
  renseigne que si la ligne existe dans `llm_generation_runs`. En mode Docker
  fake, un job peut donc terminer correctement sans ligne d'audit génération.
  Les erreurs SQL de persistance terminale sont loggées et ne produisent plus
  un faux log `job finished`.

### Tests

| Commande | Périmètre |
|----------|-----------|
| `cargo test -p astral_llm_api --test integration_services_tests` | Schémas + seed catalogue |
| `cargo test -p astral_llm_api --test integration_jobs_tests` | Validator, hashing, golden engine |
| `.\scripts\test_integration_jobs_e2e.ps1` | E2E natal_simplified async |
| `.\scripts\test_natal_from_birth_e2e.ps1` | E2E full natal (`natal_basic`) |

# Articulation horoscope

Les services horoscope V1 (`horoscope_basic_daily_natal_3_slots` et
`horoscope_free_daily`) sont cadres dans
[`HOROSCOPE_IMPLEMENTATION.md`](HOROSCOPE_IMPLEMENTATION.md). Ils ne modifient
pas le payload natal/basic existant et consomment un `chart_calculation_id` deja
calcule.

Les builders de requete horoscope dans `astral_llm_application` restent
locales au gateway: ils reconstruisent les contrats `horoscope_calculation_request`
et `horoscope_period_calculation_request` depuis le catalogue JSON du workspace
et `astral_time_window`, sans dependance directe au repository SQL du
calculateur.

Le service Premium V1 `horoscope_premium_daily_local_2h_slots` est cadre dans le
meme document. Il conserve la meme infrastructure async, ajoute une localisation
obligatoire, 12 creneaux publics de 2 heures, `local_chart` par slot et des
guards Premium dedies.

Correctif review adversariale Premium : le schema calculateur publie accepte
desormais les 12 slots Premium au niveau commun `slots.maxItems`; le guard
Premium verifie que `local_chart` contient Ascendant, MC et 12 maisons ; les
`best_slots` / `watch_slots` doivent referencer un label de timeline connu et
ne peuvent citer que les preuves planifiees pour ce creneau. Le paquet
`evidence` conserve toutes les preuves requises par les slots meme lorsque
`main_signals` reste borne a 24.

Suite de validation dediee : `scripts/test_horoscope_premium_daily_all.ps1`
regroupe les tests Rust du service, les contrats, les checks integration et le
smoke HTTP fake Premium. Elle est appelee par
`scripts/docker_update_integration_stack.ps1` pendant les smokes Docker.
Le smoke fake Premium imprime un resume de succes plutot que le payload complet :
le marqueur calculateur `FAKE_PREMIUM_LOCAL_DATA_STABLE_FOR_TESTS` reste une
donnee de test voulue dans `calculation_warnings`, sans etre remonte comme une
alerte de deroule.
Le test E2E reel Docker dedie est
`tests/e2e_real/04_horoscope_premium_daily.e2e.ps1` ; il couvre catalogue,
contrat, schema, job async Premium, calcul local `timeline[12]`, `local_chart`,
`best_slots` / `watch_slots` et absence de fuite `slot_`.

Pour `horoscope_free_daily`, `day` est uniquement un slot technique de
projection. Il ne constitue pas une section publique et ne doit jamais apparaitre
dans la reponse utilisateur.

Le refactor slot-based est maintenant integre a l'etat courant de la documentation horoscope.

## E2E reels Docker dedies (2026-06-06)

Les tests HTTP reels pour une application Docker deja demarree sont regroupes
dans `tests/e2e_real/`.

- `01_calculator_services.e2e.ps1` couvre les services calculateur publics :
  contrats, schemas, validation, natal complet, natal simplifie et horoscope
  daily-natal.
- `02_llm_sync_services.e2e.ps1` couvre les endpoints LLM synchrones :
  contrats, providers, schemas, generation, validation et lecture natal
  simplifiee orchestree.
- `03_integration_catalog_services.e2e.ps1` lit `GET /v1/services`, selectionne
  tous les services `active` / `beta`, puis soumet un job reel Docker pour
  chacun. La suite echoue si un nouveau service propose n'a pas de constructeur
  E2E explicite.
- `run_real_e2e.ps1` lance toute la suite :
  `.\tests\e2e_real\run_real_e2e.ps1`. Chaque execution produit un rapport
  Markdown dans `output/e2e_real_reports/` par defaut, ou au chemin fourni via
  `-ReportPath`. Le runner cree aussi un dossier de diagnostics avec transcript
  PowerShell et, en cas d'echec, les derniers logs Docker du worker, des API et
  de PostgreSQL.

Script de consultation manuelle :
`.\scripts\show_real_horoscope_text.ps1` soumet un vrai job
`horoscope_basic_daily_natal_3_slots` sur Docker, attend le resultat, affiche les
textes des slots et ecrit un JSON + un Markdown dans `output/horoscope_real/`.

## Utilitaire fenetre temporelle (2026-06-07)

La crate workspace `astral_time_window` fournit le module partageable
`time_window` pour transformer une intention produit en fenetre locale concrete
a fin exclusive.

- Types publics : `PeriodWindowRequest`, `ResolvedPeriodWindow`,
  `PeriodProfileDefinition`, `PeriodWindowResolver`, `PeriodWindowError`.
- Source canonique des profils : `json_db/astral_time_period_profiles.json`
  (`day`, `next_7_days`, `next_14_days`, semaines ISO et `custom_date_range`).
- La crate ne lit pas PostgreSQL directement : les definitions sont injectees
  dans le resolver par la couche appelante apres chargement DB ou fixture.
- Contrats publics : `contracts/common/period_window_request_v1.schema.json` et
  `contracts/common/period_window_response_v1.schema.json`, references dans
  `contracts/versions.json`.
- Sortie normalisee : `start_datetime_local`, `end_datetime_local`, `timezone`,
  `duration_days`, `end_exclusive = true`, avec `included_days` pour les profils
  semaine/workweek.
- Les adaptateurs horoscope period consomment cette resolution comme source
  canonique : dates incluses et bornes UTC viennent de `astral_time_window`, le
  module horoscope conserve uniquement le `scan_plan`, le scoring, le writer et
  les validations metier.

Regles principales : `next_N_days` inclut la date d'ancrage et termine a J+N a
00:00 locale ; les semaines utilisent le lundi ISO ; `custom_date_range` recoit
des dates inclusives et retourne une fin exclusive au lendemain de
`custom_end_date`.

Tests : `cargo test -p astral_time_window` ou
`.\scripts\test_time_window_service.ps1`. Le script est aussi appele par
`.\scripts\docker_update_integration_stack.ps1` dans la phase smoke, sauf avec
`-SkipSmoke`.

## E2E reel Premium period (2026-06-08)

Le service `horoscope_premium_next_7_days_natal` dispose d'un script E2E reel
dedie : `.\scripts\test_horoscope_premium_next_7_days_real_e2e.ps1`.

Il soumet le service via `POST /v1/jobs`, verifie le provider LLM reel,
l'absence de fallback, le scan `six_hour_7_days` a 28 snapshots, la timeline 7
jours, `strategy`, 3 a 5 `domain_sections`, `best_windows` non vide,
`watch_windows` coherentes avec `watch_summary`, les references
`source_snapshot_keys`, les evidence publiques et la limite dure `premium_rich`.
Depuis V1.1, Premium produit `watch_summary.status = "low"` avec 1 a 3
`watch_windows` douces quand aucune tension forte ne ressort mais que des
signaux exploitables existent. `status = "none"` reste reserve aux cas sans
signal exploitable. Les `best_windows` doivent avoir des titres et `best_for`
differencies, et `premium_scores.domain_score` mesure une couverture variable
des themes/evidence plutot qu'un placeholder constant.
Le script est appele par `test_horoscope_premium_next_7_days_all.ps1`,
`test_horoscope_period_all.ps1` et `docker_update_integration_stack.ps1` quand
les options de reel period sont activees.

## Module text_reprocessing v1 isole (2026-06-08)

Un module Rust dedie au retraitement des textes LLM a ete ajoute sans branchement
aux flux applicatifs existants.

- Contrats extensibles : `astral_llm_domain::text_reprocessing`.
- Pipeline et processors : `astral_llm_application::text_reprocessing`.
- Services couverts par fixtures isolees : `horoscope_daily`,
  `horoscope_period`, `natal_theme`, `natal_simplified`,
  `calculator_projection`, `prompt_trace`, `shared`.
- Le module reprend les fonctionnalites de sanitation, typographie, longueur,
  anti-repetition, humanisation de libelles, normalisation `astro_basis`,
  validation qualite, fallback, guidance prompt et formatting trace.
- Les anciennes fonctions restent la source de verite runtime : aucun appel
  existant n'a ete remplace.

Documentation dediee : `docs/TEXT_REPROCESSING_MODULE.md`.
Reviews adversariales : `docs/reviews/text_reprocessing/`.

Tests cibles :

```powershell
cargo test -p astral_llm_domain text_reprocessing
cargo test -p astral_llm_application text_reprocessing
```

Les tests dedies sont stockes dans `tests/text_reprocessing_domain_tests.rs`
et `tests/text_reprocessing_application_tests.rs`, puis rattaches aux crates par
targets `[[test]]`.

## Refacto surfaces API calculateur internes (2026-06-17)

Vague progressive sans breaking change : `astral_calculator_http` conserve les
aliases legacy `/v1/calculations/*`, mais publie les routes canoniques
inter-services `/v1/internal/calculations/*`. Le client calculateur utilise
desormais ces routes internes. `astral_gateway` reste la facade publique
recommandee pour `/v2/natal/*` et `/v2/horoscope/*`.

Invariants de couche :

- `astral_calculator` reste le moteur et ne prend pas de dependance HTTP/Axum.
- `astral_calculator_http` reste un adapter HTTP technique du calculateur.
- Aucun renommage de crate, service Docker ou conteneur dans cette vague.
- Les contrats JSON publics existants et les routes legacy restent compatibles.

Verification :

```powershell
cargo test -p astral_calculator_http --test astral_calculator_http_tests
cargo test -p astral_calculator_http --test astral_calculator_http_unit_regression_tests
cargo test -p astral_gateway
cargo test -p astral_llm_api --test integration_jobs_tests
cargo test -p astral_llm_api --test astral_llm_tests
```

Reviews :

- `docs/reviews/astral_calculator_refactor/REV-CALCULATOR-INTERNAL-API-SURFACE-2026-06-17.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-CALCULATOR-INTERNAL-API-SURFACE-2026-06-17.md`

## Refacto consommateurs API calculateur internes (2026-06-17)

Deuxieme vague sans breaking change : les scripts, E2E, helpers et outils de
developpement qui appellent directement le calculateur utilisent desormais les
routes canoniques `/v1/internal/calculations/*`. Les anciens endpoints
`/v1/calculations/*` restent actifs uniquement pour compatibilite, contrats
OpenAPI, tests legacy et documentation de transition.

Invariants de couche :

- Les nouveaux consommateurs internes du calculateur utilisent
  `/v1/internal/calculations/*`.
- Les aliases `/v1/calculations/*` ne sont pas supprimes et restent testes.
- Aucun payload JSON, port Docker, nom de crate, service ou conteneur ne change.
- `astral_gateway` reste la facade publique recommandee pour les appels
  externes.
- Un test de gouvernance interdit le retour des anciens chemins dans les
  consommateurs internes courants, avec une allowlist stricte pour la
  compatibilite.

Verification :

```powershell
cargo test -p astral_calculator_http --test astral_calculator_http_tests
cargo test -p astral_calculator_http --test astral_calculator_http_unit_regression_tests
cargo test -p astral_calculator --test refactor_governance_tests
cargo test -p astral_gateway
cargo test -p astral_llm_api --test integration_jobs_tests
cargo test -p astral_llm_api --test astral_llm_tests
```

Optionnel Docker :

```powershell
.\scripts\docker_compose_smoke.ps1
.\scripts\test_natal_simplified_calculator.ps1
```

Reviews :

- `docs/reviews/astral_calculator_refactor/REV-CALCULATOR-INTERNAL-CONSUMERS-2026-06-17.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-CALCULATOR-INTERNAL-CONSUMERS-2026-06-17.md`

## Branchement text_reprocessing service par service (2026-06-08)

Le module `text_reprocessing` est branche progressivement via
`astral_llm_application::text_reprocessing_service_adapter`.

- `prompt_trace`: `format_compiled_messages` delegue a `reprocess_prompt_trace`.
- `natal_simplified`: sanitation et typographie postprocess deleguent a
  `reprocess_natal_simplified`.
- `horoscope_daily`: les rendus fake daily passent par
  `reprocess_horoscope_daily` apres construction structurelle.
- `horoscope_period`: les reponses provider passent par
  `reprocess_horoscope_period` apres repair structurel et avant validation.
  Le retraitement periode est limite aux controles techniques, a la typographie,
  a la longueur et a la repetition; il n'applique pas `HumanizeLabels` et ne
  canonicalise pas le lexique metier.
- `natal_theme`: la lecture finale orchestree passe par
  `reprocess_natal_theme` apres assemblage.
- Fixtures editoriales premium: `EditorialValidator` valide une copie de lecture
  via `reprocess_natal_theme_with_context`; `AstroBasisDensityProcessor`
  complete les chapitres selon `min_astro_basis_per_chapter` uniquement depuis
  `allowed_evidence_by_chapter` pour les lectures multi-chapitres, ou
  `allowed_evidence_keys` pour un payload mono-chapitre.
- `calculator_projection`: helper `reprocess_calculator_projection` disponible;
  aucun point runtime direct n'a ete identifie dans `astral_llm_application`.

Reviews de connexion: `docs/reviews/text_reprocessing_connection/`.
Fixtures de migration: `tests/fixtures/text_reprocessing_migration/`.

Verification residuelle corrigee: `cargo test -p astral_llm_api --test
astral_llm_editorial_fixtures` est passant. Les fixtures sources ne sont pas
modifiees; le retraitement est applique sur une copie de validation.

## Correction findings refacto astral_calculator (2026-06-18)

Vague de fermeture des findings restants apres audit du refactor
`astral_calculator` : ports applicatifs, repository runtime residuel,
`shared::astro_math` purifie et suppression des fallbacks horoscope
synthetiques `derived_*`.

Invariants de couche :

- Les services applicatifs importent les ports `application::ports`, pas
  `infra/db`.
- Le wiring PostgreSQL reste dans `runtime::build_runtime_service`.
- `runtime_repository.rs` reste un helper residuel court ; les repositories ne
  wrappent plus `RuntimeRepository`.
- Les etats de mouvement sont resolus depuis les references DB chargees au
  runtime.
- Un horoscope sans transits reels ne fabrique plus de faits astrologiques
  synthetiques ; il expose un warning `missing_transit_data`.
- Les contrats JSON publics et les routes existantes sont conserves.

Verification :

```powershell
cargo test -p astral_calculator
cargo test -p astral_calculator --test refactor_governance_tests
cargo test -p astral_calculator_http --test astral_calculator_http_tests
```

Reviews :

- `docs/reviews/astral_calculator_refactor/REV-APPLICATION-PORTS-followup-1.md`
- `docs/reviews/astral_calculator_refactor/REV-RUNTIME-REPOSITORY-SPLIT-followup-1.md`
- `docs/reviews/astral_calculator_refactor/REV-SHARED-ASTRO-MATH-followup-1.md`
- `docs/reviews/astral_calculator_refactor/REV-HOROSCOPE-CANONICAL-CATALOG-followup-1.md`
- `docs/reviews/astral_calculator_refactor/REV-HOROSCOPE-DERIVED-FALLBACKS-followup-1.md`
- `docs/reviews/astral_calculator_refactor/REV-GLOBAL-FINDINGS-CORRECTION-2026-06-18.md`

## Boucle adversariale findings refacto calculateur (2026-06-18)

Re-review apres la premiere correction globale: le split de
`runtime_repository.rs` est durci par une facade `runtime_queries.rs` courte et
des modules SQL internes par domaine, et le dernier catalogue horoscope code en
dur dans `period.rs` est retire.

Invariants:

- `runtime_repository.rs` reste un helper residuel de compatibilite.
- `runtime_queries.rs` reste une facade courte; les requetes SQL vivent dans
  `infra/db/runtime_queries/*`.
- Les corps supportes et mappings theme horoscope viennent du catalogue DB.
- Les calculateurs horoscope ne contiennent plus les anciennes sources
  `derived_*` ni la liste de corps transitants historique.

Verification:

```powershell
cargo check -p astral_calculator
cargo test -p astral_calculator --test refactor_governance_tests
cargo test -p astral_calculator
cargo test -p astral_calculator_http --test astral_calculator_http_tests
```

Review:

- `docs/reviews/astral_calculator_refactor/REV-GLOBAL-FINDINGS-CORRECTION-LOOP-001-2026-06-18.md`

## Boucle adversariale IDs runtime delegates a PostgreSQL (2026-06-21)

Les ecritures runtime de `astral_chart_calculations`,
`astral_calculated_house_cusps`, `astral_calculated_chart_object_positions`,
`astral_calculated_aspects`, `astral_interpretation_signals` et
`astral_interpretation_generation_payloads` ne calculent plus leurs `id` via
`LOCK TABLE` + `MAX(id) + 1`.

Invariants:

- les inserts runtime omettent `id` et recuperent l'identifiant de
  `astral_chart_calculations` via `RETURNING id`;
- le bootstrap PostgreSQL (`scripts/import_json_db_to_postgres.py`) cree ces
  tables runtime avec `generated by default as identity` pour la colonne `id`;
- `tests/runtime_identity_bootstrap_tests.rs` interdit tout retour a un
  allocateur manuel dans les queries runtime et tout retrait de la liste
  `IDENTITY_TABLES` cote bootstrap.

Verification:

```powershell
cargo test -p astral_calculator --test runtime_identity_bootstrap_tests
cargo test -p astral_calculator --test runtime_tests
cargo test -p astral_calculator --test natal_reuse_policy_tests
cargo test -p astral_calculator --test refactor_governance_tests
```

Review:

- `docs/reviews/astral_calculator_refactor/REV-RUNTIME-IDENTITY-BOOTSTRAP-2026-06-21.md`

## Boucle adversariale goldens engine contract (2026-06-19)

Correction ciblee des tests de contrat moteur apres regeneration des goldens:
les axes de maisons utilises par `engine_contract_tests` sont reconstruits
depuis les seeds avec la meme contrainte canonique que la query runtime
(`house_a.number < house_b.number`, tri par maison source). Le writer du golden
engine utilise maintenant la reponse typee pour limiter le bruit de
regeneration, tandis que les assertions restent en comparaison JSON.

Invariants:

- Les labels d'axes de maisons du test viennent des seeds referentiels, pas de
  fallbacks calcules en dur.
- Le test contractuel ne depend plus de l'ordre physique des membres d'axes dans
  `astral_house_axis_members.json`.
- La comparaison fonctionnelle des goldens reste independante de l'ordre des
  proprietes JSON.

Verification:

```powershell
cargo fmt --check
cargo test -p astral_calculator --test engine_contract_tests -- --test-threads=1
cargo test -p astral_calculator --test refactor_governance_tests
cargo test -p astral_calculator
```

Review:

- `docs/reviews/astral_calculator_refactor/REV-ENGINE-CONTRACT-GOLDENS-2026-06-19.md`

## Maintenabilite P2/P3 (2026-06-19)

Cette vague type le lifecycle de calcul (`CalculationStatus`,
`CalculationProgressState`) sans changer les valeurs persistées en base, découpe
`natal_calculation_service.rs` en sous-modules applicatifs privés, ajoute un
parsing typé de `visibility_context` dans `chart_facts`, et déprécie les aliases
historiques de `lib.rs` sans casser la compatibilité publique.

Invariants:

- Les colonnes SQL `status` et `progress_state` restent inchangées en base et
  sont seulement mappées côté Rust.
- `features/natal/application` n’expose pas de nouvelle API publique ; le split
  reste en `pub(super)`.
- `facts_json`, `calculation_notes_json` et `payload_json` restent des blobs de
  compatibilité ; seule la lecture de `visibility_context` est typée dans cette
  vague.
- Les aliases racine du crate restent disponibles pour les consommateurs
  externes, mais le code interne ne doit plus les utiliser.

Verification:

```powershell
cargo test -p astral_calculator --test refactor_governance_tests
cargo test -p astral_calculator --test natal_reuse_policy_tests
cargo test -p astral_calculator --test position_fact_context_tests
cargo test -p astral_calculator
cargo test -p astral_calculator --features "swisseph-engine,test-utils" --test simplified_natal_tests
```

Reviews:

- `docs/reviews/astral_calculator_refactor/REV-MAINTAINABILITY-P2P3-2026-06-19.md`
- `docs/reviews/astral_calculator_refactor/REV-MAINTAINABILITY-P2P3-2026-06-19-adversarial-loop-1.md`
- `docs/reviews/astral_calculator_refactor/REV-MAINTAINABILITY-P2P3-2026-06-19-followup-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-MAINTAINABILITY-P2P3-2026-06-19.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-MAINTAINABILITY-P2P3-2026-06-19-adversarial-loop-1.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-MAINTAINABILITY-P2P3-2026-06-19-followup-1.md`

## Refactor boundaries et constantes contractuelles (2026-06-21)

Cette vague retire les derniers codes contractuels directement inline dans le
métier `astral_calculator` pour les recentrer dans des constantes nommées:
les systèmes de maisons Swiss Ephemeris, le code zodiacal tropical des
réponses horoscope et le code langue natal restent explicites mais ne sont plus
éparpillés dans les assemblages JSON ou les branches métier. La duplication
entre horoscope daily et period est réduite via un helper applicatif privé de
chargement du contexte transit.

Invariants:

- Les codes `tropical`, `placidus`, `whole_sign`, `equal` et `porphyry`
  restent inchangés fonctionnellement, mais sont regroupés derrière des
  constantes dédiées.
- Les réponses horoscope daily et period continuent d'exporter le même contrat
  JSON public.
- `HoroscopeService` garde l'orchestration applicative, sans nouveau trait ni
  nouvelle architecture.

Verification:

```powershell
cargo fmt --check
cargo test -p astral_calculator --test refactor_governance_tests
cargo test -p astral_calculator --test refactor_governance_runtime_tests
cargo test -p astral_calculator --test refactor_governance_review_tests
cargo test -p astral_calculator --test horoscope_builders_tests
```

Reviews:
- `docs/reviews/astral_calculator_refactor/REV-GOVERNANCE-SPLIT-2026-06-21.md`
- `docs/reviews/astral_calculator_refactor_feature_boundaries/REV-GOVERNANCE-SPLIT-2026-06-21.md`
# 2026-07-03 - Public reading evidence summary

- Ajout de `reading.evidence_summary` dans la sortie `NatalReadingResponse`.
- La section est construite post-LLM par `astral_llm_application`, depuis le payload astrologique calcule, sans generation LLM.
- Tous les champs affichables sont localises dans la langue effective de la lecture (`fr`, `en`, `es`, `de`).
- Les scores publics utilisent `evidence_strength_v1` avec `score`, `strength_code` et `strength_label`.
- Les labels de force, themes publics et termes de preuve sont charges depuis le catalogue canonique LLM, avec bootstrap SQL dans `llm_i18n_canonical.sql`.
- Le frontend doit lire `reading.evidence_summary` pour la section de preuves et ne plus exposer les champs bruts `calculation`, `chart_emphasis`, `reason_details`, `supporting_factors` ou `importance`.
- Verification ciblee : `cargo test -p astral_llm_api --test astral_llm_tests`.
- Verification contrats : `cargo test -p astral_llm_api --test contracts_publish_tests`.

# 2026-07-04 - Profil natal Basic 10 chapitres

- Le profil `natal_basic` passe de 6 a 10 chapitres fixes pour enrichir la
  lecture sans activer les contraintes Premium.
- Sequence Basic: `identity`, `emotional_life`, `relationships`, `career`,
  `communication_mind`, `family_roots`, `resources`, `inner_conflicts`,
  `talents`, `growth_path`.
- Les cibles de longueur passent a `170/220/340` mots par chapitre, avec une
  structure compacte de 4 paragraphes de 40 a 85 mots et un signal
  d'expansion actif sur tous les chapitres Basic.
- Les gates qualite restent non bloquants: `evidence.enabled = false`,
  `quality.blocking_gate = false`; Basic exige toutefois 2 references
  astrologiques interpretatives valides par chapitre pour garantir la matiere
  de lecture sans activer les packs evidence Premium.
- Impact attendu: augmentation notable des tokens emis et recus, car 4 prompts
  chapitre supplementaires sont generes et chaque chapitre vise environ 20 %
  de texte en plus que la version precedente.
- Apres modification du JSON, synchroniser la base avec
  `.\scripts\manage_natal_interpretation_profiles.ps1 -Submit`, puis redemarrer
  `astral_llm_api`.
- Verification ciblee:
  `cargo test -p astral_llm_api --test astral_llm_interpretation_profile_tests`,
  `cargo test -p astral_llm_api --test astral_llm_tests`,
  `cargo test -p astral_llm_api --test astral_llm_evidence_planner_tests`.
