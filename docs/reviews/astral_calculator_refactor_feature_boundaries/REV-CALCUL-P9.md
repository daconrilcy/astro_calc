Avancée — Les dix-huit routes et neuf services actifs ou bêta utilisent les contrats versionnés.
Blocage — Aucun sur P9 après quatre corrections et leur relecture indépendante.
Décision — Qualifier les deux plateformes en P10 avant toute activation.

# Revue P9 · Frontières des consommateurs

Statut: closed

Aucun finding ouvert

## T1 · Douze routes de la passerelle

Le plan prévoit treize chemins de production pour cette tâche.
Les huit modules de départ sont `astral_contracts/src/{common,natal}.rs`
et `G/{contracts,routes,clients,ports,natal,error}.rs`. Les cinq
autres chemins sont les schémas de naissance et de demande publique
et réponse publique à remplacer (trois retraits et deux créations).
Pour la naissance versionnée, la progression et les raccordements,
porter le plafond à vingt et un chemins avec les huit ajouts suivants.

- `contracts/common/birth_input_common_v2.schema.json` et
  `contracts/public/natal_calculation_progress_v1.schema.json` pour
  la précision civile et la réponse intermédiaire sur le chemin public.
- `G/lib.rs` pour les réexports des types effectivement consommés.
- `G/natal/{calculation,reading}.rs` pour isoler l’adaptation des
  calculs et celle de la génération. `G/natal.rs` compte déjà 679 lignes.
- `H/auth.rs` pour lier le thème de la passerelle à l’empreinte du
  secret et au client technique. La clé du calculateur est partagée
  entre utilisateurs de la passerelle. Sans cette distinction, un
  futur horoscope pourrait accepter le numéro du thème d’un tiers.
  Les travaux de fenêtre gardent leurs propres contrôles de reprise.
- `astral_gateway/Cargo.toml` et `Cargo.lock` pour les dépendances
  de validation déjà présentes dans le workspace et les adaptateurs
  de recette HTTP réels. Pas de nouvelle technologie ni d’appel payant.

Les routes publiques restent en `/v2/`. La version de l’enveloppe
natale passe à 3. L’erreur de migration précède toute interprétation
d’une ancienne entrée. Les schémas et les tests qui les utilisent
doivent identifier les versions candidates. Le registre de diffusion,
les exemples et les scripts sont synchronisés en T5. Ne pas modifier
les horoscopes avant T2. Aucun déploiement intermédiaire.

V12 couvre les deux écoles avec un calculateur de recette réel et un
générateur factice instrumenté. Exiger une progression sans résultat,
la reprise avec le secret initial, le refus croisé, et l’absence de
génération sur fenêtre. Les preuves exactes restent disponibles au
demandeur, y compris sur les chemins d’inspection.

Avis préalable favorable du relecteur indépendant sur les 21 chemins.
Les tests du registre et de la passerelle doivent charger les schémas
de cette révision. Les dépendances de test servent à la liaison HTTP
locale, au contrôle de schéma et à la vérification des données SQL.
V01 a rejeté le premier montage, qui référençait directement le calculateur
dans les dépendances de test de la passerelle et incorporait les schémas
à cet endroit. Les contrats JSON de réponse reviennent à
`astral_contracts/src/natal.rs`. Le montage HTTP et le nettoyage ciblé
de ses fenêtres sont placés dans `tests/calculation_support/`, utilisé
uniquement en recette. La passerelle de production appelle le calculateur
par le réseau. Les deux contrôles de gouvernance restent inchangés.

## T2 · Six routes d’horoscope

Prévoir une extension du plafond de 16 à 25 chemins de production.
Dans `L/application/horoscope/`, les quatorze modules suivants portent
les validations et l’adaptation des deux familles.

- `types.rs`, `mod.rs` et `calculation.rs` pour identifier l’entrée,
  vérifier une seule fois les liens entre les faits et la projection
  et partager ce contrôle entre les deux parcours.
- `daily/{public_request,calculation_request,validators,scoring,writer_request}.rs`
  pour les entrées, la géographie locale, la notation et la sélection.
- `period/{public_request,calculation_request,validators,evidence,semantic_brief,runtime_helpers}.rs`
  pour les bornes, le plan de lecture et les liens de preuves. Retirer
  le rejet d’un aspect valide fondé sur la dernière tranche de notation
  éditoriale. Garder la limite du profil astrologique contrôlé.

Les deux modules `G/{clients,horoscope}.rs` complètent le budget initial.
Les neuf chemins supplémentaires correspondent aux quatre schémas
d’entrée `contracts/llm/horoscope_{daily_natal,basic_daily_natal,premium_daily_local,period_natal}_request_v3.schema.json`,
à `astral_contracts/src/services.rs` pour le mappage de la passerelle,
à `G/{ports,routes,lib}.rs` pour transmettre le secret du thème à la
seule frontière du calcul et publier le type de réponse, et à
`L/api/routes.rs` pour vérifier la concordance du service demandé
avant de choisir le générateur. L’enregistrement des dépendances de test
et les tests associés sont comptés séparément. N’utiliser que les
chemins nécessaires. Les schémas du texte restent inchangés si
leur sous-contrat est compatible.

Les six chemins restent en `/v2/horoscope`. Le corps v3 identifie le
service par la route, l’école et la version par des champs obligatoires.
La réponse transporte le calcul v2 entier, la sélection puis la lecture.
Le contrôle V12 croise les écoles et les demandeurs sur le même thème.
Le bloc 13a doit exercer les constructeurs réels, la géographie Premium,
la séparation ciel courant et natal et l’indépendance à l’ordre des faits.
Les jobs attendent T3. Aucun déploiement intermédiaire.

Avis préalable favorable à 25 sous réserve d’isoler les contrats
partagés avec les jobs. Les quatre nouveaux fichiers ont leur propre
identifiant v3. La réponse `horoscope_reading_response_v3` est émise
par `G/horoscope.rs`. Les descripteurs actifs des jobs, leurs schémas
et leur orchestration restent sur la révision de départ jusqu’à leur
migration. La passerelle utilise des constructeurs et des contrôles
d’enveloppe distincts qui appellent les mêmes fonctions de projection.
Les contrôles portent sur trois corps, deux cadres de relations, le
carré Mars–Uranus de B, les doublons, les permutations, les douze
créneaux de chaque lieu à Paris et Sydney, le refus avant génération
d’un ancien contrat, d’un mauvais service ou profil et la confidentialité
du secret. Seul le calculateur reçoit cet en-tête.

Le relecteur a levé la réserve sur cette délimitation. La revue finale
doit encore vérifier les séparations sur la version réalisée.

Demande complémentaire avant édition de `G/error.rs` en T2. Porter le
plafond de 25 à 26 chemins pour que `CONTRACT_MIGRATION_REQUIRED`
indique le contrat attendu pour la route sollicitée. L’erreur de T1
recommande actuellement un natal même lors d’une demande d’horoscope.
V12 doit identifier la bonne famille dans cette consigne, sans recopier
les champs de la demande.

Avis préalable favorable à cette extension. Préserver le statut 422
et distinguer le message du natal de celui des six horoscopes.

V12 révèle ensuite un défaut en amont. L’école contraire à celle du
thème rend 422 avec le diagnostic générique `INVALID_CALCULATION_INPUT`.
La règle D5 exige 409. Réserver un vingt-septième chemin,
`C/features/horoscope/application/horoscope_service.rs`, pour distinguer
une incompatibilité de profil ou de révision d’un identifiant invalide.
Réutiliser le diagnostic de liaison déjà défini par
`application/chart_context.rs` et traduit par `shared/error.rs`.
V11 doit vérifier précisément 409 et `CHART_INCOMPATIBLE` en quotidien
et en période. V12 doit conserver ce diagnostic sans génération. Aucun
changement du calcul, de la sélection ou des permissions.

Avis préalable favorable à cette extension. Un identifiant de thème
positif absent et un thème d’un autre demandeur reçoivent le même
diagnostic d’incompatibilité sans exposer de faits. Le défaut 502
de la lecture sur sept jours est traité séparément au stade de la
sélection de lecture.

## T3 · Portée des jobs et séparation des versions

Le plafond initial de 19 chemins recouvre le catalogue
`json_db/llm_integration_services.json`, les trois nouveaux schémas
`contracts/llm/integration_job_{request,response,status}_v2.schema.json`,
`L/api/{api_contracts,auth,integration_routes,routes}.rs`,
`L/domain/integration.rs`,
`L/application/{engine_reading,astro_fact_extractor,simplified_reading,integration_job_validator,integration_job_result}.rs`,
`L/infra/{job_persistence,canonical_json_hash}.rs`, le SQL
`astral_llm/crates/astral_llm_infra/sql/llm_jobs.sql`, le garde de
`L/worker/main.rs` et la sortie `L/infra/mercure_publisher.rs`.
Conserver les versions v1 des enveloppes si elles sont encore nécessaires
aux autres services. Seuls les services qui appellent le calculateur
adoptent les nouvelles enveloppes. Les services de lecture sur contenu
fourni conservent leurs données et leur politique de diffusion.

Porter le plafond à 26 en réservant les sept chemins suivants.

- `scripts/import_json_db_to_postgres.py` et
  `astral_llm/crates/astral_llm_infra/sql/007_calculation_job_scope.sql`
  pour ajouter le delta à l’exécuteur V02, installer les prérequis absents
  sur 006, migrer et contrôler le catalogue dans la même transaction, y
  compris en mise à niveau. Préserver la construction d’une base historique
  nécessaire à la recette. Les scripts de démarrage attendent T5.
- `L/api/integration_routes/{catalog,access}.rs` pour séparer publication
  des descripteurs et authentification des consultations. Le fichier
  d’origine fait 619 lignes. Le statut et l’audit d’une génération
  rattachée ne doivent offrir aucune lecture par identifiant seul.
- `L/infra/job_persistence/submission.rs` pour les requêtes de soumission
  et de déduplication transactionnelle. Le module existant fait 518 lignes
  avant ajout de la portée. La possession du traitement sera vérifiée en T4.
- `L/application/astro_fact_extractor/{projection,rulership}.rs` si la
  prise en charge des sous-contrats conservés nécessite de toucher
  l’extracteur de 951 lignes. Préserver les preuves typées et les
  contrôles des profils de lecture gelés. Aucun changement de style ni
  de méthode de génération.

La clé technique authentifiée, le locataire et l’empreinte du secret
du demandeur forment la portée du nouveau job. Une même clé
d’idempotence peut ainsi être utilisée par deux demandeurs sans collision.
Une répétition identique dans la même portée retrouve le même travail.
Un changement de contenu ou d’école sur cette clé rend 409. Une nouvelle
soumission distincte nécessite une nouvelle clé. Aucun retour de résultat
historique comme résultat de la nouvelle génération. Les contrôles
incluent les chemins concurrents, les refus d’accès, l’absence d’envoi
sur succès et erreur et l’abonné Mercure témoin.

Aucune modification de génération payante ni publication réelle. Le
catalogue de recette, les vérifications de schéma et les restrictions
d’accès précèdent la mise en service des workers de T4.

Avis préalable favorable au plafond de 26 pour T3. Inclure les six
horoscopes, dont le catalogue indique `calculation_mode=none` même
si leur orchestration appelle le calculateur. Conserver les cinq
services `*_from_payload` en v1. Vérifier 007 sur installation neuve,
sur 006 sans tables de jobs ni de générations et sur copie peuplée,
puis rejouer sans effet. Vérifier la protection de `/v1/runs/{run_id}`
pour les identifiants publics et de génération, y compris dans
l’intervalle précédant le rattachement du résultat au job.

Dans les 26 chemins de T3, remplacer la réserve pour
`L/application/astro_fact_extractor/rulership.rs` par la seule fonction
`supports_integration_service` de `L/application/integration_job_executor.rs`.
Le contrôle des capacités à la soumission y compare les deux contrats
natals aux versions retirées. Sans ce changement les services sont
annoncés disponibles et refusés en 501. La projection conservée ne
nécessite pas de nouveau module de maîtrise. L’exécution par le worker
reste en T4, sans ouverture de l’admission entre les deux tâches.

## T4 · Possession et progression d’un job

Les huit chemins d’exécution initiaux sont
`L/infra/{job_persistence,calculator_client}.rs`,
`L/application/integration_job_executor.rs`,
`L/worker/{main,calculator_port}.rs`, `L/domain/integration.rs`,
`astral_llm/crates/astral_llm_infra/sql/llm_jobs.sql` et le delta
`008_calculation_job_lease.sql` du même dossier. Pour assurer le
traitement d’un seul bloc par prise et le contrôle effectif de la
possession, porter le plafond à dix-sept en ajoutant neuf chemins.

- `scripts/import_json_db_to_postgres.py` applique 008 et vérifie le
  schéma à l’installation et au rejeu. Les bases 007 sans travaux
  et avec résultats antérieurs doivent pouvoir migrer après drainage.
- `L/infra/job_persistence/{submission,lease}.rs` partagent la
  représentation chargée du job et séparent les transitions sous
  verrou des opérations de soumission. Le statut de reprise possède
  sa progression. Chaque tentative réserve en transaction son propre
  identifiant d’audit avant la génération.
- `L/application/core/calculator.rs` distingue les réponses 202 et 200
  au passage du port. `L/application/horoscope/orchestrators.rs`
  vérifie l’enveloppe et les deux cadres de faits par le même contrôle
  que la passerelle avant toute sélection. Le contrat de rendu de job
  dans `L/application/integration_job_result.rs` sépare les fenêtres
  des lectures prêtes.
- `L/worker/{lib,runtime}.rs` exposent la boucle réelle d’une prise à
  la composition du binaire et aux deux workers de recette. Les arrêts
  contrôlés doivent rester dans les tests. Les lectures échues ne
  produisent aucune mutation ou publication tardive.
- `L/api/integration_routes.rs` affiche la progression confirmée de
  la reprise au seul propriétaire. Pas de résultat intermédiaire.

La première demande et le rejeu après panne doivent s’accorder avec
la gestion de reprise de P6. Le client technique du worker et le secret
interne dérivé pour son job n’exposent jamais le secret du demandeur.
Le lien entre natal et horoscope exact doit fonctionner pour ce demandeur
et échouer pour les autres. Vérifier les échéances sur l’horloge de
PostgreSQL et faire concourir les deux workers sur la même base de recette.
Le catalogue et le garde de publication de T3 restent en vigueur.

Avis préalable favorable aux dix-sept chemins. Le statut `queued`
avec progression confirmée permet la poursuite sans nouvel état public.
La décision d’écriture doit contrôler l’heure effective après le verrou,
y compris si la prise a expiré pendant l’attente. Le premier appel
peut être rejoué avec les mêmes identifiants en cas de panne avant
confirmation locale. Un identifiant de génération distinct est réservé
pour chaque prise, même si le worker perd ensuite la possession.

La course réelle sur un natal exact a exposé une rupture supplémentaire.
La traduction des libellés change aussi les identifiants de faits dans
le message du fournisseur. Une réponse qui recopie cet identifiant échoue
ensuite au contrôle des preuves. Porter le plafond de T4 de dix-sept à
dix-huit avec le seul `L/application/astro_payload_normalizer.rs` pour
préserver `id` autant que `fact_id` lors de la traduction. Garder les
libellés traduits et vérifier la reprise d'un identifiant d'angle sans
filtrage compensatoire dans le double. Aucun changement de composant gelé.

Avis préalable favorable à ce dix-huitième chemin. Le relecteur a
retrouvé la traduction de `ic` entre deux séparateurs dans `id`.
La preuve attendue est la validation d'un identifiant d'angle transmis
sans adaptation depuis le message effectivement remis au fournisseur.

## T5 · Bascule coordonnée

V14 relève 91 chemins suivis avant retrait, dont 38 sous `tests/`,
18 sous `contracts/` et neuf scripts. Le contrôle complémentaire des
routes construites dynamiquement identifie les scénarios de jobs
et d'horoscopes, les appels de `tests/e2e_real/` et le proxy de
l'interface de recette, qui ne transmet pas les en-têtes de reprise.
Les seuls imports Rust des neuf alias sont le test des anciens alias
et les chaînes de vérification de la gouvernance.

Le plafond initial de quatorze fichiers d'exécution ne couvre pas
l'ensemble des émetteurs et lecteurs. Première extension proposée à
dix-neuf chemins pour l'installation et le serveur, avant le retrait
des autres constructeurs. Les chemins de recette, tests, manifestes de
tests, exemples et documentations restent comptés à part selon le plan.

- Neuf chemins pour l'installation et la lecture de la révision.
  `scripts/{import_json_db_to_postgres.py,docker_bootstrap.ps1,docker_update_integration_stack.ps1,manage_integration_services.ps1,lib/calculation_migrations.ps1}`,
  `C/infra/db/migrations/009_calculation_admission.sql`,
  `H/reference_status.rs`, `L/infra/persistence.rs` et
  `L/infra/persistence/schema.rs`. Le delta 009 complète l'installation
  des prérequis LLM et prépare les contrôles de version. Les deux modes
  de démarrage vérifient le même état, sans réécriture du catalogue.
  La séparation des méthodes de vérification réduit la taille du module
  de persistance. Le retour par le même exécuteur doit protéger aussi
  une restauration antérieure à 009. Bloquer les producteurs et borner
  les deux séquences avant réouverture. Le contrôle V02 Linux utilisera
  le transport PostgreSQL de recette sans exposer le socket Docker.
- Dix chemins pour la surface de calcul.
  `C/lib.rs`, `H/{app,routes,lib,schema_registry,state,auth}.rs`,
  `H/routes/{horoscope,natal}.rs` et `contracts/calculator/openapi.yaml`.
  Un seul routeur et un seul registre publient les contrats actifs.
  Le serveur appelle le contrôle précédent avant l'écoute et garde
  les deux familles de chemins et le diagnostic des anciennes entrées.
  Les neuf alias et leur test exclusif disparaissent. Les tests de
  gouvernance vérifient l'absence des alias et les usages canoniques.
  Les contrôles HTTP de référence et les essais de géométrie restent
  couverts par les nouveaux appels.

L'inventaire des constructeurs et de leurs dépendances conduit à
quarante-neuf chemins avec les trente suivants.

- Seize chemins de transport et de contrat.
  `astral_contracts/src/services.rs`, `G/{ports,clients,horoscope}.rs`,
  `L/api/{api_contracts,routes,integration_routes/catalog}.rs`,
  `L/application/integration_job_executor.rs`,
  `L/application/horoscope/{types,calculation,daily/calculation_request,period/calculation_request,daily/public_request,period/public_request}.rs`,
  `contracts/versions.json` et `contracts/llm/openapi.yaml`.
  La passerelle et les jobs utilisent les mêmes contrats avec choix
  explicite. Supprimer les anciennes émissions des clients et les
  retours sans profil, en préservant les contrats de projection valides
  et la lecture des résultats historiques. Vérifier quels appels de
  rendu interne servent réellement une projection compatible avant retrait.
- Douze schémas à retirer des émissions. Dans `contracts/calculator/`,
  les quatre `astro_{engine,simplified_natal}_{request,response}_v1`
  et les quatre `horoscope_{period_,}calculation_{request,response}`.
  Dans `contracts/llm/`, les quatre
  `horoscope_{daily_natal,basic_daily_natal,premium_daily_local,period_natal}_request`.
  Ces noms portent le suffixe `.schema.json`. Maintenir les définitions
  de projection encore référencées par les enveloppes v2 et par les
  lecteurs de résultats. Remplacer les exemples publiés.
- Les deux adaptateurs de recette `tests/service_test_ui/service-test-ui.js`
  et `scripts/start_service_test_ui.ps1` sont inclus par prudence dans
  le décompte. Sans changement graphique, l'interface doit aussi envoyer
  le choix et la portée du demandeur. Aucun enregistrement des secrets
  dans les exemples ou les journaux.

Le retrait des constructeurs internes du calculateur sera borné à
partir des appels restant après la bascule. Les scripts de recette
constatés par V14 relèvent de la même tâche. Ne pas modifier le
périmètre gelé ni appeler de fournisseur réel.

L'avis préalable confirme 47 chemins de production et deux adaptateurs
de recette. Le relecteur demande d'inclure explicitement un cinquantième
chemin, `C/infra/db/runtime_queries/projection.rs`. Sa vérification
`projection_labels_ready` exige encore 006. Cette requête reste dans
l'adaptateur PostgreSQL et vérifiera 009 avant l'ouverture du serveur.
Le contrôle des identifiants porte sur la même séquence dans chacune
des deux bases. Les anciennes chaînes nécessaires au diagnostic
`CONTRACT_MIGRATION_REQUIRED` restent distinctes des émissions.

### Complément après retrait du routeur historique

Les appels restants ont été recherchés par symboles, y compris les
constructeurs qui ne contiennent aucun nom de version. Proposition
de porter le plafond de cinquante à quatre-vingt-cinq chemins, avec
trente-cinq chemins supplémentaires et retrait limité aux opérations
remplacées. Les modules cités qui restent nécessaires ne sont pas
supprimés dans leur entier.

- Trois chemins de contrôle. `H/routes/candidate.rs` doit reconnaître
  une version retirée portée uniquement par `schema_version` lors de la
  validation. `L/application/horoscope/reference_data.rs` abandonne le
  champ qui fournissait une domification implicite.
  `L/application/integration_job_validator.rs` ne doit pas rendre
  recevable une ancienne enveloppe de calcul. Préserver les données de
  lecture sur contenu fourni et les réponses v1 historiques.
- Neuf chemins dans le calculateur pour les anciennes façades.
  `C/{main,bootstrap/cli,engine/mod,engine/request,engine/response,engine/resolve,engine/env,engine/application/runtime_facade_service,runtime/mod}.rs`.
  La CLI et le serveur utilisent déjà les entrées avec choix.
  Les constructeurs de réponses v1, les prises de paramètres historiques
  et les méthodes publiques remplacées permettent encore d'exécuter
  un calcul sans ce choix. Conserver les types nécessaires aux projections
  et les points d'entrée de préparation avec profil de P2.
- Douze chemins pour le simplifié.
  `C/features/simplified/{mod,request,response,resolve,service,payload,facts,ephemeris_calc,uncertainty_window,repository,application/mod,application/simplified_natal_service}.rs`.
  Retirer le calcul simplifié sans profil et l'échantillonnage remplacé.
  Les signes stables, les limites, le contenu compatible et le parcours
  exhaustif de P6 restent disponibles. Migrer V06 et les essais simplifiés.
- Cinq chemins pour l'horoscope.
  `C/features/horoscope/{mod,daily,period,application/mod,application/horoscope_service}.rs`.
  Supprimer les anciennes méthodes de calcul sans contrôle du thème
  et leurs alias. Garder les projections et la géométrie effectivement
  utilisées par le service de P7.
- Six chemins pour le natal.
  `C/features/natal/application/{mod,natal_calculation_service,workflow,reuse_policy,persisted_position_reuse,snapshot_loader}.rs`.
  Retirer le traitement et la reprise qui précèdent l'identité de P5.
  Préserver la préparation, les instantanés, les faits et la projection
  encore utilisés. Transposer les tests de source et les contrôles
  d'architecture sur les chemins réellement actifs, sans affaiblir les
  invariants de couche, de persistance et de reprise.

Les chemins de tests et leurs enregistrements restent hors plafond.
Toute nouvelle dépendance entraînant une modification de production
hors de cette liste doit être identifiée avant intervention.

Avis favorable sur les 35 chemins. Garder les préparations de V05–V06,
`present_window_signs` et les DTO de signes et limites utilisés par
`C/runtime/windows.rs`. Conserver les identifiants de projection imbriqués
des horoscopes et les lecteurs des résultats antérieurs.

### Contrôle de G et fin de la migration au démarrage

Proposition de quatre chemins supplémentaires, soit un plafond de 89.
Le calcul complet de G avec Placidus renvoie 500 à la validation de
la sortie. La CLI de diagnostic produit une chaîne complète de huit
éléments pour Uranus en traditionnelle et deux pour Saturne et Pluton
en moderne. Le seul refus de validation est `maxItems: 7` dans
`contracts/calculator/natal_structured_v14.schema.json`. Le moteur de P4
calcule déjà les chaînes jusqu'au premier retour, conformément à D3.
Corriger ce maximum en 11 sur la définition de chaîne uniquement.
Le contenu, les champs, les types, la règle de calcul et les lecteurs
sont inchangés. Cette correction du validateur accepte aussi toutes
les données v14 précédemment valides. Si une évolution de projection
s'avère requise, réexaminer sa version selon P8-T2 avant modification.

Trois autres chemins concernent le code de démarrage LLM.
`L/infra/persistence/records.rs` reçoit le bloc de gestion des écritures
idempotentes et de lecture des audits de `persistence.rs`, encore à
813 lignes après le retrait du chargement automatique.
`L/infra/{lib,sql_script}.rs` suppriment la déclaration et l'exécuteur SQL
de démarrage désormais inutilisé. La migration reste le seul chemin de
mise à jour des contrats.

Le témoin AC07 de B sur le routeur basculé rend 503 sans nom de
fichier. Ajouter `H/error.rs` comme quatre-vingt-dixième chemin pour
exposer uniquement le nom de fichier Swiss attendu, validé, sans
chemin local ni détail interne. Rejouer les deux suppressions
indépendantes dans les copies de recette.

Avis favorable sur ces cinq chemins. Les deux sorties de G ont été
revalidées indépendamment en mémoire en modifiant seulement le maximum.
La fin de cycle est incluse dans les onze positions autorisées. Les
anciens lecteurs des sous-contrats compatibles restent en service.
Le nom de fichier n'est rendu que pour une source Swiss identifiée.
Les requêtes SQL des enregistrements restent inchangées.

### P9-T5 · Dernier accès obsolète du moteur

Extension proposée à 91 chemins. Le retrait des anciens points d’entrée
laisse dans `C/engine/calculation_refs.rs` six fonctions publiques de
sélection implicite par variables d’environnement et valeurs par défaut.
La recherche dans les sources et les tests ne trouve que leur déclaration
et leur réexport par `C/engine/mod.rs`, déjà inclus. Retirer le fichier
et ces réexports. Vérifier la compilation des cibles et les refus CLI,
ainsi que la sélection explicite sur le parcours nominal.

Le compilateur identifie également `reference_datetime_utc`, dans
`C/shared/time.rs`, comme inutilisée après la bascule. Porter le budget
à 92 pour supprimer cette fonction privée qui ne lisait que les minutes
et ses seuls imports devenus orphelins. Conserver la résolution civile
à la seconde, couverte par V06 et V10.

Avis favorable après vérification indépendante des symboles dans
l’ensemble du code Rust. Les six sélecteurs ne figurent que dans les
définitions et le réexport. La résolution horaire active reste inchangée.

### P9-T5 · Ordre des écritures d’audit des jobs

Extension proposée à 93 chemins. La première demande réelle de
`natal_basic` sur la pile de recette tente d’insérer la trace des
explications avant le début du run. La clé étrangère
`llm_generation_prompt_traces_run_id_fkey` refuse l’écriture. L’identifiant
apparaît ensuite dans `llm_generation_runs`. Ajouter
`L/application/generate_reading_use_case.rs` pour ouvrir l’audit
avant le premier appel d’explication du job, avec son identifiant
déjà réservé. Garder une seule ouverture, une seule terminaison et
les contrôles de possession. Ne pas modifier les composants éditoriaux
gelés. Vérifier la trace et son parent, les erreurs, le refus aux tiers
et les deux workers.

Avis favorable. La préparation des explications intervient avant
`execute_with_audit` dans les deux parcours concernés. Réutiliser
l’ouverture et la terminaison de cette méthode, placer la préparation
après l’ouverture confirmée et garder la lecture ordinaire sans
préparation. Le fichier compte déjà 977 lignes à la base de P9.
Respecter la limite de trente lignes supplémentaires dans ce fichier.

Extension proposée à 94 chemins. Le premier découpage donnerait
1 035 lignes dans le cas d’utilisation, soit 58 de plus. Extraire
la construction et l’implémentation du contexte d’audit dans
`L/application/run_audit_context.rs` ou, selon la déclaration de
module existante, `L/application/generate_reading_use_case/run_audit_context.rs`.
Retenir un seul fichier, privé, sans réexport public ni modification
des types sérialisés. Vérifier la taille après formatage.

Avis favorable pour le sous-module privé
`L/application/generate_reading_use_case/run_audit_context.rs`.
La déclaration reste dans le parent. Ni `lib.rs` ni l’API publique
n’ont besoin d’évoluer.

### P9-T5 · Jour sans transit sélectionné

Un appel réel de la passerelle sur `/v2/horoscope/period/free`
rend 502 pour la semaine du 14 juin 2026 à Paris. Le constructeur
et le calculateur répondent 200. Le rendu refuse trois listes vides
avec un 422. Le thème du 15 juin 1990 à 14 h 30 à Paris, en
traditionnel, donne 4, 3, 4, 0, 1, 1 et 1 transits vers le natal.
Le 17 juin doit rester dans la période sans recevoir d’intensité fictive
ni de preuve d’un jour voisin.

Extension proposée de 94 à 98 chemins au plus. Ajouter
`contracts/llm/horoscope_period_writer_request.schema.json` et
`L/application/horoscope/period/semantic_brief_validation.rs`.
Le résumé quotidien ne peut porter des listes vides et une intensité
absente que si le jour n’a aucune preuve. Contrôler dates et liens.
`period/semantic_brief.rs` et `period/validators.rs` figurent déjà dans P9.
Inclure seulement si nécessaire `period/response_repair.rs` et
`period/writer.rs` pour respecter cette absence aux trois niveaux,
sans introduire de signal ni de substitution. Contrôler les réponses
des six services, le cas réel, les clés déplacées et les omissions.
Conserver les contrats des calculs et les preuves des jours renseignés.

Avis favorable à 98 avec substitution. Retenir le schéma de réponse
`contracts/llm/horoscope_period_response.schema.json` à la place de
`period/response_repair.rs`, qui recopie déjà les preuves de la date.
Le schéma de rédaction, la validation du résumé et le rédacteur sont
les trois autres chemins. Conserver les sept dates dans les chronologies
Basic et Premium, sans fabriquer de thème ni de ton. Le jour sans
preuve ne constitue pas un repère de la version Free. Identifier la
révision des deux schémas avec le catalogue des versions et documenter
la portée des listes vides dans les enveloppes v3.

Porter le plafond à 99 pour
`L/application/horoscope/period/contract_validators.rs`. Le contrôle
commun impose des clés chaque jour à la ligne 171. Adapter ce contrôle
partagé en associant les clés aux dates de la demande. Conserver
l’unicité et la présence des sept dates et le refus des références
étrangères, sans passer à côté du contrôle commun dans un appelant.

Avis favorable. Limiter l’exception à la chronologie. Les marqueurs
gardent leur règle et chaque entrée sans preuve reste vérifiable.

### P9-T5 · Contrôle de la lecture effective

La pile réelle sur `p9_t5_d_live` produit un HTTP 200 marqué
`available` même lorsque la lecture de `/v2/natal/full/basic` contient
`failed`. L’exemple du 15 juin 1990 à Paris reproduit un chapitre
`communication_mind` sans les deux preuves exigées. La passerelle
doit refuser les réponses d’échec et les objets non conformes avant
publication, sans renvoyer le diagnostic interne. Vérifier ce cas dans
les tests et exiger le succès de la lecture dans le script de recette.

Extension proposée à 100 chemins pour
`L/providers/fake_provider.rs`. Le double de recette doit reprendre
les identifiants admissibles de son entrée pour les chapitres, sans
en inventer ni modifier les règles du moteur éditorial. Vérifier le
cas reproduit et les parcours natal simple et complet. Les fichiers de
passerelle et les scripts de recette relèvent déjà de P9.

Avis indépendant favorable au chemin 100. Le double conserve les seuils de mots protégés et ne doit retenir que des preuves admissibles. Le témoin sans deuxième preuve reste un échec. Aucun assouplissement de la validation éditoriale.

Extension proposée à 101 chemins si le diagnostic le confirme.
Le calculateur HTTP doit compiler seul les schémas 2020-12 publiés
avec les mêmes règles que dans le workspace. Rendre explicite dans
`astral_calculator_http/Cargo.toml` la fonctionnalité `draft202012`
du validateur déjà utilisé. Les dates impossibles ont donné deux codes
distincts en recette. Tester la même erreur avec les deux compilations.
Les schémas métier de natal restent du ressort de `astral_contracts/src/natal.rs`
(T1), y compris l'accès au schéma publié de réponse de lecture.

Avis indépendant favorable au chemin 101. L’activation reste locale
à la dépendance existante. Conserver le dialecte de chaque schéma,
notamment Draft 7 pour la lecture, et vérifier les deux compilations.

## Revue du candidat · Portée des quotas et des diagnostics

Pour R1 et R2, proposition de porter T4 de dix-huit à vingt et un
chemins avec `C/application/ports/windows.rs`,
`C/application/window_calculation.rs` et
`C/infra/db/window_repository.rs`. Les plafonds de calcul, de nombre
et de volume doivent distinguer deux demandeurs d’un client technique.
Utiliser une identité de quota stable par propriétaire pour les jobs
successifs, sans remplacer le secret propre au job ni affaiblir
l’autorisation de reprise. Garder les quotas globaux. Réutiliser les
frontières HTTP, worker, CLI et client déjà couvertes. Le domaine
d’intégration de T4 peut porter la liste fermée des diagnostics de
reprise. Vérifier 410, 404 et 409 jusqu’à la consultation du job,
sans texte libre du calculateur. Le correctif du catalogue R3 relève
du chemin déjà couvert par T3.

Avis favorable à T4 dans la limite de vingt et un chemins sans
migration. Les reprises conservent une authentification propre au job.
Pour R4, le chemin de lecture des audits de T5 doit vérifier le registre
durable et les travaux historiques dans le même instantané que la
lecture de l’audit. Les accès autorisés restent fonctionnels.

Pour R5, proposition de deux chemins supplémentaires pour T1, de
vingt et un à vingt-trois, `astral_contracts/Cargo.toml` et
`astral_contracts/src/natal/identity.rs`. Les adaptateurs de la passerelle
et du client des jobs doivent rejeter un instant ou une fenêtre d’un
autre jour. Mutualiser la vérification des dates, heures, décalages et
bornes civiles en réutilisant chrono et chrono-tz déjà verrouillés dans
le projet. Aucun calcul astronomique dans les contrats partagés.
Rejeter également une progression sur une demande exacte.

Avis préalable favorable à T1 dans la limite de vingt-trois chemins.
La comparaison temporelle ne doit imposer ni durée de journée fixe,
ni fuseau implicite. Ne pas confondre deux instants d'une heure répétée.
Le retrait de la limite de 256 réponses intermédiaires dans l’interface
de recette relève des consommateurs de V14.

## Correction 2 proposée pour R7

Étendre T1 de vingt-trois à vingt-cinq chemins en incluant
`astral_time_window/src/lib.rs` et `astral_time_window/src/civil.rs`.
Partager le calcul pur de l’union des secondes UTC entre le calculateur
et le contrôle des réponses terminales. Conserver les erreurs du domaine
dans le calculateur. Les contrats peuvent ainsi vérifier chaque segment
sans importer une fonctionnalité du calculateur ni recopier les règles
de fuseau. Réutiliser la dépendance du workspace, sans nouvelle bibliothèque.

Avis préalable favorable à T1 sur vingt-cinq chemins. Les types et les
erreurs du calculateur restent inchangés. Comparer les segments entiers
et le total recalculé. Circonscrire le parcours aux bornes de la demande,
sans parcourir une durée imposée par la réponse. Contrôler le trou de
couverture sur les deux adaptateurs et conserver les cas historiques,
les journées de 23 et 25 heures et l’absence de zone dans V09.

Pour R7, étendre T4 de vingt et un à vingt-deux chemins en incluant
`astral_llm/crates/astral_llm_infra/Cargo.toml`. Tokio est déjà une
dépendance des tests de cette bibliothèque. Le déclarer pour l’exécution
permet de déporter le parcours exhaustif des secondes hors du traitement
asynchrone du client. Sans cette déclaration, la construction du client
échoue avec E0433. Aucun nouveau paquet dans le workspace.

Avis favorable à T4 sur vingt-deux chemins. Le manifeste déjà touché
pour la validation des schémas compte aussi dans le périmètre de T4.
Le workspace fournit le moteur multithread nécessaire. Une seule
déclaration couvre l’exécution et les tests sans changer de version.

## R8 · Transactions partageant les connexions des jobs

Proposition de porter T4 de vingt-deux à vingt-six chemins. Inclure
`L/infra/{lib.rs,transaction.rs,persistence.rs,persistence/records.rs}`
dans la limite de T4. Les deux derniers sont déjà comptés pour T5.
Les prises et la soumission sont dans le périmètre de T4. Le cache
des explications partage le pool du worker. Les réservations idempotentes,
la soumission et l’audit peuvent également rendre une connexion à leur
pool pendant l’annulation d’une opération. Déplacer la protection
privée de la connexion de bail dans un module commun à l’infrastructure.
Protéger les six démarrages de transaction, y compris les validations
sans écriture et les retours anticipés. Ne modifier ni les contrats,
ni les requêtes métier, ni le schéma, ni la configuration des pools.

Avis préalable favorable à T4 dans la limite de vingt-six chemins.
Le recensement confirme deux ouvertures pour le bail, une pour la
soumission, deux pour l’idempotence et l’audit et une pour le cache.
Une fin normale, y compris un retour anticipé de lecture ou un conflit,
doit confirmer la validation ou l’annulation de la transaction avant
réutilisation. Vérifier la réacquisition sur un pool minimal et l’absence
de verrou résiduel depuis une connexion indépendante.

La relecture indépendante finale sur `8574b259` confirme la garde
commune aux six ouvertures de transaction. Les fins normales valident
la réutilisation et les abandons écartent la connexion. Les changements
de frontières de P9 sont clos avec le verdict CLEAN.
