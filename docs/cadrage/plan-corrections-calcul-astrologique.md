Avancée — Les dix constats de l’audit sont répartis en dix lots vérifiables, depuis la première réponse natale jusqu’à la recette de bout en bout.
Blocage — Les anomalies du moteur restent ouvertes. Les tests de la version corrigée ne pourront être exécutés qu’après son implémentation.
Décision — Exécuter P1 en premier. La diffusion du nouveau contrat dépend de la migration coordonnée des consommateurs et de la réussite de P10.

# Plan d’implémentation · Exactitude et complétude du calcul astrologique

## Header

| Repère | Valeur |
|---|---|
| Source audit | [Audit de référence](audit-calcul-astrologique.md), commit `9efc931`, moteur `eb61f8642925164354934d40ecb8a09682aeb30d` |
| Conception | [Contrat de correction, exigences et critères](contrat-corrections-calcul-astrologique.md) à `ff4afde9be02a97a95a7542f99cf02d60a79d736`, **DESIGN READY** |
| Planning date | 24 décembre 2026 |
| Target workspace | `C:\dev\astral\astral_calculation`, `main`, Rust et PostgreSQL |
| Planning mode | plan only, no code changes |
| Confidence | medium — constats reproductibles et chemins identifiés. Le coût des fenêtres et la migration multi-clients restent à mesurer |
| Plan quality check | passed — autocontrôle documentaire en section 10. Les recettes produit restent NOT RUN |

**Résultat à livrer.** Pour une naissance précise, le client doit pouvoir recalculer la lecture à partir de faits exhaustifs et de conventions explicites. Pour une heure incertaine, il doit voir ce qui reste vrai et ce qui change, avec les intervalles correspondants. Deux utilisateurs qui choisissent des écoles différentes doivent pouvoir expliquer leurs écarts. Une source Swiss manquante doit empêcher tout résultat trompeur.

## 1. Audit Digest

Huit constats bloquants et deux importants. Le noyau astronomique est conservé. Sur 30 positions comparées au JPL, les écarts maximaux étaient de 0,2592″ et 0,2178″. Les défauts concernent surtout l’heure retenue, les règles appliquées, l’association des faits et les pertes à la restitution. Les 413 tests passés sur la base de l’audit n’ont pas empêché huit 503 sur 32 thèmes, deux 500 locaux et 16 inversions de phase. Les 32 thèmes ne représentent que huit instants distincts.

La première livraison ferme les erreurs de projection et d’installation. La suite établit la preuve de chaque fait, fiabilise les horoscopes puis expose le résultat et vérifie ses consommateurs. Les cas C, E, G, la frontière de 0° et les permutations du ciel sont les témoins prioritaires. Le cadre et les limites de l’exactitude sont ceux de D1 à D6 du contrat. Aucune promesse de validité prédictive.

## 2. Freshness Check

- `git diff --stat eb61f86..ff4afde` ne contient que l’audit et le contrat. Arbre propre avant rédaction. Aucun autre plan correctif courant suivi dans `docs/cadrage/`. Les anciennes vagues de refactorisation et leurs tests de gouvernance restent des contraintes de l’existant.
- Inspection de `Cargo.toml`, `Cargo.lock`, des manifestes des composants ci-dessous, de `rust-toolchain.toml`, de l’image de calcul, des deux railguards, des requêtes SQL, de `json_db/`, des contrats et appelants. Les six fichiers locaux de `ephe/se-2026a/` sont présents et ignorés par Git. Aucune instance Docker Astral active identifiée lors des commits de conception. Aucun service lancé pour le plan.
- Le référentiel initial est une révision brouillon non verrouillée. Les deux écoles ont 39 règles d’orbe actives chacune, de valeurs homologues. Le moderne ne possède que trois domiciles. Les tables de calcul, de prédiction et d’interprétation ne sont pas interchangeables. Le service d’horoscope lit un thème par ID indépendamment du mécanisme de réutilisation. La relecture et le premier montage écartent les cuspides.
- Au démarrage, refaire V00, vérifier les données réellement importées et les signatures des ports. Rejouer les témoins sur la base du futur lot. Les séries chiffrées de l’audit sont des entrées de diagnostic. Un succès qui passe par `SKIP`, un retour anticipé ou une fausse implémentation Swiss n’est jamais une preuve de recette.

## 3. Planning Assumptions

**Safe.** Le porteur a tranché Q09 (deux écoles au choix explicite), Q06 (stabilité et variantes avec intervalles) et Q07 (refus sans fichiers Swiss). Ces décisions structurantes écartent respectivement le profil unique, le résultat stable seul et le calcul de secours. La session principale en conserve la source dans le contrat. D1 à D6 fixent les autres choix du plan. Toute dérogation touchant une garantie retourne en revue de conception.

**Validation needed.** Valider sur Windows x64 MSVC et Linux x86-64 Bookworm l’accès natif, les fichiers, la migration et l’achèvement des fenêtres. Conserver les recettes hors réseau à partir de données de test versionnées. Séparer références indépendantes et contrôles de branchement utilisant le même moteur.

**Decision gate.** Aucun choix métier manquant pour détailler les lots. Le mandat courant s’arrête au plan. Voir section 8 pour l’autorisation d’exécution et la bascule.

### Carte des responsabilités

Dans les tâches, `C/` signifie `astral_calculator/src/`, `H/` signifie `astral_calculator_http/src/`, `G/` signifie `astral_gateway/src/` et `L/x/` signifie `astral_llm/crates/astral_llm_x/src/`. `N/`, `S/` et `O/` désignent respectivement `C/features/natal/`, `C/features/simplified/` et `C/features/horoscope/`. `DB/` désigne `C/infra/db/`. Les accolades énumèrent des fichiers frères. Un nom précédé de + désigne une création proposée.

| Actuel | Propriétaire cible | Sens des dépendances et preuve attendue |
|---|---|---|
| `C/domain/{chart_facts,natal_input,references}.rs` et types dispersés | Domaine, types de profil, faits et identité de fenêtre | Aucune dépendance vers produits, transport, stockage, tests |
| `S/ephemeris_calc.rs`, `O/{daily,period}.rs` et règles numériques sous `N/payload/` | `C/astrology/` pour temps, ciel, aspects, maisons, transits, stabilité | Calculs communs vers domaine. Seul l’adaptateur Swiss manipule l’état natif |
| `C/application/{ports,chart_context,transient_chart}.rs` et services des trois produits | Application et produits, chargeurs, sélection et coordination | Ports spécialisés dans `C/application/ports/`, aucune lecture SQL ou import interne entre produits |
| `DB/runtime_queries/`, dépôts et `C/runtime/` | Infrastructure pour SQL et reprise, composition dans le runtime | Implémenter les ports, aucun arbitrage d’école dans SQL. Vérifier la révision lue sous transaction |
| `C/engine/`, `H/`, `G/`, `L/application/` | Contrats et adaptation des faits | Consommer le même résultat. Aucun second calcul, aucune règle canonique locale |

Tout nouveau module suit `nom.rs` avec enfants `nom/*.rs`. Respecter les `mod.rs` existants sans conversion générale. Vérifier manuellement que les façades modifiées ne font que déclarer, réexporter explicitement ou déléguer. Justifier un maintien de logique locale. Aucun assemblage ordinaire par `#[path]`, aucun test en production. Enregistrer les suites Rust de `tests/` dans le manifeste du composant concerné. Le contrôle V01 vaut à chaque tâche.

## 4. Finding Traceability

Le numéro rattache chaque ligne aux REQ, UC, AC et RISK-F du [contrat](contrat-corrections-calcul-astrologique.md). Les lots indiqués portent la preuve principale. P10 rejoue l’ensemble.

| Audit finding | Severity | Disposition | Task IDs / gate | Notes |
|---|---|---|---|---|
| A01 · Projection | High · BLOQUANT | Planned | P1-T2, P1-T3, P5-T2, P8-T1 | Rôles, disponibilité, 32/32 et reprise |
| A02 · Transits | High · BLOQUANT | Planned | P2-T2, P7-T1 à P7-T3, P9-T2 | Trois corps, deux cadres de relations, sept jours |
| A03 · Premium local | High · BLOQUANT | Planned | P7-T1, P7-T4, P9-T2 | Deux lieux × douze créneaux |
| A04 · Phases | High · BLOQUANT | Planned | P2-T1, P4-T1, P5-T1, P8-T1 | 93 orientées, 4 exactes, 114 indéterminées sur cohorte |
| A05 · Maisons | High · BLOQUANT | Planned | P4-T2, P4-T3, P5-T1 | Cuspides, angles, maîtres, chaînes et scores |
| A06 · Incertitude | High · BLOQUANT | Planned | P2-T3, P3-T1, P6-T1 à P6-T4, P8-T2, P9-T1 à P9-T4 | Entrées, fenêtres, progression, reprise et droits |
| A07 · Précision | High · BLOQUANT | Planned | P3-T1 à P3-T3, P5-T1, P8-T3, P10-T1 | Source effective, temps, limites, erreurs |
| A08 · Exhaustivité | High · BLOQUANT | Planned | P4-T3, P5-T1, P8-T1 à P8-T3, P9-T1 à P9-T4 | Faits et références sans SQL |
| A09 · Conventions | Medium · IMPORTANT | Planned | P2-T1 à P2-T3, P4-T1 à P4-T3, P5-T2, P9-T1 | Deux écoles, seuils et traçabilité |
| A10 · Installation et contrats | Medium · IMPORTANT | Planned | P1-T1, P1-T4, P8-T2, P8-T3, P9-T1 à P9-T5, P10-T2 | Base vierge, CLI, inventaire, migration et retrait des chemins obsolètes |

## 5. Recommended Sequence

Chaque ligne est un lot distinct. L’ordre est volontairement séquentiel. Les fondations se vérifient en isolation avant le raccordement des clients. Les versions intermédiaires ne doivent pas être annoncées comme corrigées. Les contrôles Vxx sont définis en section 7.

| Phase et tâches | Objectif et invariant de sortie | Avant → cible | Mesure | Dépendance et arrêt |
|---|---|---|---|---|
| P1 · T1–T4 | Pouvoir obtenir un thème valide | Installation bloquée, 24/32 → deux bases vierges, 32/32 et CLI B | V02–V04 | Aucune. Stop si catalogue masqué |
| P2 · T1–T3 | Une demande choisit une seule révision complète | 12+3 maîtres et aucune sélection → 12+12 et deux profils isolés | V05 | P1. Stop si choix implicite |
| P3 · T1–T3 | Un ciel d’origine connue par instant | Deux chemins divergents → un calcul brut et zéro repli accepté | V06 | P2. Stop si source invérifiable |
| P4 · T1–T3 | Chaque relation se déduit des faits | 16 inversions, 18 maîtres et 16 angles en défaut → zéro divergence sur les témoins | V07 | P3. Stop si une cohorte est perdue |
| P5 · T1–T2 | Retrouver les mêmes faits en reprise | Deux pertes de cuspides → zéro perte, une seule issue durable | V08 | P4. Stop si version ambiguë |
| P6 · T1–T4 | Une fenêtre publiée est intégralement contrôlée | Dernier échantillon → 100 % des secondes admissibles, zéro succès partiel | V09 | P5. Stop si une variation disparaît |
| P7 · T1–T4 | Un fait horaire appartient au bon instant et au bon cadre | 2/7 signes, 0/3 maisons, deux 500 → 7/7, 3/3, 24 créneaux conformes | V10 | P6. Stop si dépendance à l’ordre |
| P8 · T1–T3 | Une réponse vérifiable sans requête SQL | B, 2 signaux pour 22 aspects historiques → intégralité du nouvel ensemble et zéro lien orphelin | V11 | P7. Stop si troncature ou accès indu |
| P9 · T1–T5 | Tous les appelants respectent le nouveau contrat | Appelants figés sur la version antérieure → zéro émission obsolète, une issue par job | V12–V14 | P8. Stop si mélange de versions |
| P10 · T1–T2 | Résultat et retour arrière démontrés | Contrôles ponctuels → matrice qualifiée sur deux cibles, reprise et repli opérationnel exercés | V15–V16 | P9. Stop sur écart, saut de test ou réserve requise |

**Prérequis de chaque lot.** DOCUMENT — audit, contrat, plan relus, `AGENTS.md`, [railguard général](../../RAILGUARD.md) et [calculateur](../../astral_calculator/RAILGUARD.md). CODE — révision donnant les sorties du lot précédent, contrôles et revue de cette révision, aucun changement tiers chevauchant. EXECUTION — autorisation du lot, V00, cible isolée, accès aux seules ressources requises. P1 démarre avec la base décrite en section 2 et les documents validés. Chaque lot laisse sources, tests, données et documentation rejouables, avec versions, mesures et réserves consignées.

**Stratégie de transition.** P1 utilise les contrats actuels. P2 à P7 construisent et vérifient les opérations candidates via des tests directs et des adaptateurs de recette enregistrés, sans imposer une école implicite aux anciens clients. Préparer en parallèle dans ces lots les nouveaux types requis. P8 vérifie les nouvelles routes sur le routeur candidat. Maintenir les anciennes routes nécessaires aux clients en cours de migration jusqu’à P9, avec discrimination par version de corps, sans conversion silencieuse. P9 bascule et retire le chemin antérieur dans le même lot avant publication. Aucune diffusion partielle de P2 à P9. Préserver une compilation et une instance locale cohérentes à chaque commit en regroupant les changements indissociables.

## 6. Task Backlog

**Convention de lecture.** Chaque titre donne le livrable. La première ligne identifie priorité, constat, propriétaire, dépendance directe et plafond de fichiers de production. Ajouter uniquement les tests, fixtures, enregistrements Cargo et documents directement associés. Tout plafond supérieur à trois couvre un changement atomique précisé dans la tâche. Pour l’accepter, vérifier le nombre réel ou documenter et faire revoir le dépassement exact avant élargissement. Chaque mesure Vxx désigne à la fois la commande, sa provenance et le contrôle de l’invariant avant → après. L’arrêt local s’ajoute à celui du lot. « Retour » décrit la reprise sûre sur la cible de recette, sans effacement de données partagées.

### P1 · Débloquer la restitution

#### P1-T1 · Amorcer une base vierge dans le bon ordre

High · A10 · Infrastructure · Dépend de rien · Scope budget 5 pour garantir le même aiguillage entre initialisation et mise à niveau sur les deux commandes d’exploitation.
Dans `scripts/import_json_db_to_postgres.py` et `scripts/docker_bootstrap.ps1`, séparer génération SQL et choix de cible. Exiger une cible explicite contrôlée, refuser de réinitialiser une base peuplée. Installer le schéma `astral_llm/crates/astral_llm_infra/sql/llm_interpretation_profiles.sql`, charger les cinq profils de `config/natal_interpretation_profiles/` puis le référentiel et les clés étrangères. Conserver un seul ordre d’amorçage. Documenter dans `docs/GUIDE_DEBUTANT_DOCKER.md`. Dans `scripts/docker_update_integration_stack.ps1` et le bootstrap, confier à `scripts/lib/+calculation_migrations.ps1` l’exécution commune des migrations sur cible explicitement contrôlée, selon le protocole V02. Fermer tout chemin d’import destructif sur une base existante.
**V02** · Échec de dépendance → deux initialisations réussies avec comptages de référence et zéro clé ignorée. Simuler l’absence d’un profil, une base partiellement installée et une erreur SQL entre deux étapes. Vérifier la réexécution sans altération et le refus d’admission sur version incomplète. Arrêt si cible implicite ou perte de table. Retour à une autre base de recette vide.

#### P1-T2 · Séparer intensité et tonalité

High · A01 · Projection · Dépend de P1-T1 · Scope budget 6 pour synchroniser vocabulaire, résolution et contrat de rendu.
Contrôler `json_db/astral_aspect_interpretive_effects.json` et `json_db/astral_projection_label_definitions.json` avant modification. Ajouter en base le libellé spécifique d’absence de tonalité par langue exposée. Dans `C/engine/projection/{dynamics,clean_text,types}.rs`, résoudre par rôle et garder le modificateur distinct. Une valence inconnue reste en erreur. Fournir le delta SQL de mise à niveau des libellés sous `DB/migrations/` dès P1.
**V03** · Échec sur C et E → rendu conforme sans affecter une vraie tonalité. Tester absence, présence et famille inconnue dans `tests/projection_label_catalog_tests.rs`. Arrêt sur libellé générique. Retour groupé du code et des références de recette.

#### P1-T3 · Vérifier les références avant de déclarer le service prêt

High · A01 · Infrastructure et HTTP · Dépend de P1-T2 · Scope budget 3.
Aligner `DB/{projection_repository,runtime_queries/projection}.rs` et `H/reference_status.rs` sur les combinaisons de rôles et langues réellement requises. Mettre la matrice A–H et les requêtes de référence dans `tests/fixtures/calculation/`, partagées par les futures suites. Dans `tests/astral_calculator_http_tests.rs`, échouer si le référentiel nominal manque.
**V03** · 24/32 → 32/32 à schéma valide. C et E aux quatre niveaux, témoin sans conjonction, comparaison premier appel/relecture. Retirer un libellé requis, vérifier indisponibilité, restaurer, vérifier disponibilité. Arrêt sur test sauté. Retour par restauration de la fixture propre.

#### P1-T4 · Rétablir la CLI Swiss

Medium · A10 · CLI et dépôt · Dépend de P1-T3 · Scope budget 3.
Aligner `DB/runtime_queries/reference/systems.rs`, `DB/models.rs` et `C/engine/calculation_refs.rs` sur `astral_coordinate_reference_systems.frame_family`. Vérifier type de repère et correspondances code/ID. Décrire dans le guide la fonctionnalité Cargo nécessaire et le diagnostic sans moteur.
**V04** · Échec `category_id` → B identique en CLI/API à métadonnées volatiles exclues. Tester repère inconnu et compilation sans Swiss. Arrêt si la CLI force le géocentrique malgré une demande invalide. Retour à la requête antérieure en retirant l’annonce de disponibilité.

### P2 · Identifier les règles

#### P2-T1 · Publier deux jeux de règles complets

High · A04, A09 · Données · Dépend de P1-T4 · Scope budget 12, une publication référentielle liée par clés étrangères.
Inspecter `json_db/astral_{systems,reference_versions,object_sign_dignities,aspect_definitions,aspect_orb_rules,aspect_orb_rule_inheritance,essential_dignity_rules}.json`. Préserver la version initiale. Dans `json_db/` et une migration SQL additive sous `DB/migrations/`, établir une révision cohérente de toutes les références nécessaires, avec tables de profil, seuils et associations si absentes. Réutiliser les données antérieures immuables par relations explicites ou les copier dans la nouvelle révision avant verrouillage. Inscrire les neuf domiciles et dix règles générales de transit de D1, les seuils de D3 et les paramètres de score. Aucune valeur éditable dans Rust. Vérifier l’unicité et bloquer la publication incomplète.
**V05** · 15 → 24 domiciles par paire de profils, cinq majeurs actifs par contexte et école, deux installations et mise à niveau identiques. Arrêt si une référence brouillon peut altérer les nouveaux calculs. Retour à la révision active précédente sans supprimer la nouvelle.

#### P2-T2 · Résoudre chaque règle avec sa justification

High · A02, A09 · Domaine et dépôt · Dépend de P2-T1 · Scope budget 7, modèle, port et chargement d’un même instantané.
Ajouter `C/astrology/+profile.rs` et `DB/runtime_queries/reference/+profiles.rs`, enregistrer les modules, étendre `C/domain/references.rs`, `C/application/calculation_references.rs` et le port de lecture. Charger par école et version. Valider les 12 signes et les classes des dix corps et angles. Implémenter le classement de D1 et tracer les candidats, la règle retenue et sa limite. Couvrir les relations directes et inverses.
**V05** · Lecture globale → résultat invariant au tri. B à 8,4796° retenu sous 10° dans les deux profils, sextile ordinaire à 4°, conflit refusé. Fixture avec deux seuils volontairement distincts, retrait d’une ligne obligatoire et test des limites juste avant, à et après. Arrêt si priorité ou sens altéré. Retour au chargeur préalable dans le seul contrat antérieur.

#### P2-T3 · Propager l’école et la précision jusqu’au cas d’usage

High · A06, A09 · Application · Dépend de P2-T2 · Scope budget 8 pour relier les types aux trois entrées et à leurs chargeurs.
Étendre `C/domain/natal_input.rs`, `C/engine/{request,resolve}.rs`, `S/request.rs`, `O/contracts.rs`, `C/application/chart_context.rs` et `N/application/snapshot_loader.rs`. Distinguer heure exacte, inconnue et approximative, dates, bornes, école, révision et profil éditorial. Vérifier la concordance du thème lié.
**V05** · Précision ignorée → saisies distinctes, choix manquant, invalide ou incompatible refusé avant calcul candidat. Tester avec le même libellé de personne et le même profil éditorial. Arrêt sur valeur implicite. Retour en désactivant le raccordement candidat.

### P3 · Unifier les mesures

#### P3-T1 · Résoudre le temps civil et les systèmes à une seule frontière

High · A06, A07 · Domaine · Dépend de P2-T3 · Scope budget 5, même validation dans les trois parcours.
Dans `C/shared/time.rs`, `C/astrology/validation.rs`, `C/engine/resolve.rs`, `S/resolve.rs` et `O/builders.rs`, appliquer D2 avant accès natif, avec ou sans heure ou lieu. Rejeter date impossible, décalage incompatible, heure ambiguë sans choix et repère non pris en charge.
**V06** · 91° et 362,3522° acceptés → refus, bornes valides atteignables sous réserve de géométrie. Tester Paris le 31/03 et le 27/10/2024 à 02 h 30, les deux décalages de l’automne, Katmandou le 01/01/2000 à 17 h 45 = B en UTC, sidéral et draconique dans chaque mode. Arrêt sur normalisation silencieuse. Retour groupé des résolveurs.

#### P3-T2 · Contrôler le temps astronomique et la source native

High · A07 · Adaptateur · Dépend de P3-T1 · Scope budget 6 pour confiner les appels natifs et leur diagnostic.
Dans `C/astrology/{swisseph_runtime,ephemeris}.rs` et `C/astrology/swisseph_runtime/+native.rs`, utiliser l’ABI de la version verrouillée, convertir selon D2, contrôler le masque d’éphémérides, les données finies et le résultat des maisons. Lire les noms effectivement utilisés sous verrou. Refuser toute priorité de chemin non maîtrisée, troncature ou repli. Propager les causes distinctes via `C/shared/error.rs` et `H/{error,reference_status}.rs`. Contrôler les capacités par date et corps, avec sondes réelles.
**V06** · Drapeau masqué → source prouvée ou refus. Rejouer les trois retraits AC07, 1750, chemin contradictoire, répertoire au seul `seas_24.se1` et Tromsø. Exercer directement le masque natif non Swiss. Arrêt au premier doute sur l’ABI ou le chemin. Retour en fermant la capacité, jamais en acceptant Moshier.

#### P3-T3 · Partager les positions sans les arrondir

High · A07 · Calcul commun · Dépend de P3-T2 · Scope budget 6 pour supprimer la seconde chaîne et raccorder ses utilisateurs.
Dans `C/astrology/{ephemeris,zodiac,angles}.rs`, `C/application/transient_chart.rs` et `S/{ephemeris_calc,service}.rs`, exposer au même port les positions avec ou sans géométrie. Supprimer le calcul julien et le classement parallèles. Garder la hauteur topocentrique géométrique distincte de la longitude géocentrique. Normaliser le cercle une fois, préserver les valeurs jusqu’aux décisions.
**V06** · Deux signes divergents → Soleil Poissons à 03:06:24 et bonne transition aux secondes adjacentes à l’ingression recalculée. Tester aussi ±0°, cuspides et station au seuil. Arrêt sur 360° publié ou perte de précision. Retour atomique des deux consommateurs.

### P4 · Corriger les relations et les scores

#### P4-T1 · Déterminer la phase instantanée

High · A04, A09 · Domaine · Dépend de P3-T3 · Scope budget 10 pour propager un état supplémentaire du modèle à ses consommateurs SQL et aux signaux.
Dans `C/astrology/{aspects,motion,transits}.rs`, `C/domain/chart_facts.rs`, `N/signals/aspect_signals.rs` et `N/payload/validate/aspects.rs`, appliquer D1 et D3. Remplacer la projection à 24 h par la variation signée. Distinguer exactitude, phase, score et filtre d’orbe. Ne pas attribuer un multiplicateur de séparation aux cas inconnus. Préparer la colonne nullable et l’énumération de `json_db/astral_calculated_aspects.json` avant consommation, avec adaptation de `DB/runtime_queries/calculation/{reads,writes}.rs` et des modèles liés dans la même révision compilable. Appliquer la migration en recette avant toute écriture candidate, puis valider le cycle complet en P5.
**V07** · 16 inversions → états AC04 sur les paires témoins. Comparer les orbes de positions recalculées autour de l’instant, réduire le pas si franchissement, contrôler B, C et G face au JPL. Tester différences de vitesse quasi nulles, rétrogradations, limites 0/180 et cible fixe. Arrêt si une paire orientable devient indéterminée. Retour au candidat précédent sans publier de phase non vérifiée.

#### P4-T2 · Calculer maîtres et secteurs par les cuspides

High · A05, A09 · Domaine · Dépend de P4-T1 · Scope budget 7 pour garder cohérents géométrie, règle et représentation du secteur.
Dans `C/astrology/{house_geometry,ephemeris}.rs` et `C/astrology/+rulership.rs`, faire de la partition géométrique et du signe de cuspide les seules sources respectives des secteurs et maîtres. Raccorder `N/payload/rules/{rulership,angles}.rs` et `N/payload/build/angles.rs`. Séparer rôle symbolique et secteur effectif.
**V07** · 18/96 et 16/64 erronés → zéro écart. Par école, vérifier les maîtres des 384 maisons avec les 96 témoins repérés, les 64 placements MC/FC et les 12 cuspides par thème, chacune des quatre méthodes, signe intercepté, maisons vides, égalité à la frontière, 0°, B IX, MC et FC. Arrêt sur attribution à partir d’un occupant ou d’une association. Retour en bloc des règles dérivées.

#### P4-T3 · Expliquer chaque terme et chaque chaîne

High · A05, A08, A09 · Domaine et assemblage · Dépend de P4-T2 · Scope budget 10 pour aligner producteurs, validateurs et références du même score.
Cibler `N/payload/build/{house_axes,rulership,accidental_dignities,dignities,lunar_phase}.rs`, `N/payload/rules/rulership.rs`, `N/payload/validate/{rulership,house_axes}.rs` et `C/domain/scoring.rs`. Extraire seulement les calculs imbriqués nécessaires dans les modules métier de P4, en réutilisant `C/astrology/rulership.rs`. Remplacer la limite silencieuse à six par un parcours avec détection de cycle. Relier les preuves à des faits typés, y compris hors sélection. Exposer poids, contribution et convention, sans cumul position/angle.
**V07** · Double voie de score et références tronquées → chaque contribution unique et somme recomposée. Tester cycles, chaînes de plus de six, réception mutuelle, 38 règles classiques, 92 dignités témoins, 320 évaluations accidentelles et huit phases lunaires avec cas complémentaires. Arrêt sur référence introuvable. Retour du groupe scores et validateurs.

### P5 · Conserver et réutiliser les faits

#### P5-T1 · Garantir un aller-retour sans perte

High · A04, A05, A07, A08 · Infrastructure · Dépend de P4-T3 · Scope budget 10, une migration intertable et la paire écriture/lecture indissociable.
Étendre les descriptions `json_db/astral_{chart_calculations,calculated_chart_object_positions,calculated_house_cusps,calculated_aspects}.json` et la migration additive avant les requêtes. Préserver les anciens enregistrements, distinguer la version de faits, contraindre les états de phase et leur booléen facultatif. Dans `DB/runtime_queries/calculation/{reads,writes}.rs`, `DB/{models,calculation_repository}.rs` et les ports concernés, ajouter la lecture des douze cuspides et conserver valeurs, sens, règles et provenance. Utiliser une transaction par résultat, y compris en échec injecté.
**V08** · Relecture incomplète → égalité des faits ordonnés et des décisions après PostgreSQL. Vérifier migration deux fois, erreur à mi-écriture, défaut de cuspide et exactitude près de 0°. Arrêt sur perte ou conversion ambiguë. Retour par rollback transactionnel ou lecteur antérieur isolé selon D6.

#### P5-T2 · Sécuriser l’identité et les reconstructions

High · A01, A08, A09 · Application · Dépend de P5-T1 · Scope budget 8, une identité à faire respecter par toutes les voies de lecture.
Modifier `C/shared/idempotency.rs`, `N/application/{workflow,reuse_policy,natal_calculation_service,persisted_position_reuse}.rs`, `C/runtime/payload_freshness.rs`, `N/payload/build/mod.rs` et `O/application/horoscope_service.rs`. Conserver les cuspides aux deux montages. Appliquer D6 avant toute réutilisation et pour un ID fourni à l’horoscope. Reprendre le verrou lors d’une reconstruction séparée, revérifier puis écrire une seule variante par identité éditoriale.
**V08** · Deux chemins perdent les cuspides → premier calcul, reconstruction et deux appels en concurrence concordent. Tester déconnexion après commit, défaillance de projection, changement d’école avec même clé, changement de version, absence de source et thème historique refusé. Arrêt sur doublon ou lecture périmée. Retour en interdisant la réutilisation du nouveau format.

### P6 · Traiter l’incertitude sans fabriquer d’instant

#### P6-T1 · Établir l’ensemble des instants possibles

High · A06 · Domaine · Dépend de P5-T2 · Scope budget 3.
Dans `C/shared/time.rs`, `S/resolve.rs` et `S/uncertainty_window.rs`, substituer aux heures échantillonnées un parcours des segments UTC admissibles de D3. Mutualiser la résolution dans le module de temps pour le natal complet. Dédupliquer les secondes et garder la raison de chaque borne.
**V09** · Fenêtre fixe → union de toutes les zones pertinentes ou d’une zone fournie. Compter 180 000 secondes pour le cas moderne de 50 h, journées civiles de 23 h et 25 h, date supprimée, Juneau 1860 et Manille 1840, intervalle explicite traversant minuit. Arrêt si une seconde manque ou est doublée. Retour en refusant la fenêtre mal résolue.

#### P6-T2 · Accumuler les faits et leurs changements

High · A06 · Calcul commun · Dépend de P6-T1 · Scope budget 5 pour une même agrégation commune et ses deux utilisateurs.
Créer `C/astrology/+uncertainty.rs`, enregistrer le module et raccorder `S/{facts,service}.rs` et `N/application/natal_calculation_service.rs`. Calculer à la seconde, sans SQL par instant. Fusionner seulement des états adjacents égaux, y compris à la jonction des blocs. Suivre arcs déroulés, extrema, proximité minimale, changements de signe, maison, maîtrise, phase, orbe, mouvement et horizon. Pour les scores variables, indiquer plage et causes. Sans lieu, exclure la géométrie locale.
**V09** · Dernière valeur ponctuelle → Scorpion stable mais rapprochement détecté sous 1° le 01/01/2000, plage proche de 210,20–235,28° à réévaluer sur les bornes retenues. Le 20/03/2024, montrer les signes possibles du Soleil et de la Lune. Tester passage double entre heures, tangence et bloc d’une seconde. Arrêt sur certitude variable. Retour à une agrégation de recette exhaustive sans diffusion.

#### P6-T3 · Stocker la progression sans exposer de faits partiels

High · A06 · Infrastructure · Dépend de P6-T2 · Scope budget 7, table, migration, port et implémentation d’un seul cycle durable.
Préparer `json_db/+astral_calculation_windows.json`, migration additive dans `DB/`, port `C/application/ports/+windows.rs` et dépôt `DB/+window_repository.rs` avec leurs déclarations. Enregistrer identité, portée, versions, état, curseur, agrégats, quota et échéances. Comparer atomiquement ancien curseur et version pour valider un bloc ou relire la progression gagnante. Protéger la phase de purge et les marqueurs d’expiration selon D6.
**V09** · Aucune reprise → même résultat qu’en un passage après crash avant et après commit, double soumission et deux validations concurrentes. Horloge de test à 24 h puis 48 h d’inactivité. Arrêt sur double décompte ou donnée conservée sans raison. Retour par isolation de la table et arrêt de l’admission.

#### P6-T4 · Piloter les blocs et les refus

High · A06 · Application et HTTP · Dépend de P6-T3 · Scope budget 9 pour lier progression, contrôle des droits et arrêt.
Créer `C/application/+window_calculation.rs`, déclarer et composer via `C/runtime/`, `H/{state,config,auth,app,error}.rs`. Appliquer la séquence D6 avant toute restitution. Séparer bloc de travail natif et transaction. Borner chaque prise à 900 secondes candidates et au quart du délai, première limite atteinte, avec capacité retenue jusqu’à la fin effective de l’appel natif. Contrôler version du montage et sources à chaque reprise, y compris état terminé. Ne pas journaliser d’entrée sensible ni de secret.
**V09** · Pas de protocole → progression strictement croissante en nominal, 202 sans faits puis 200 complet. Tester droits, 409, 410 puis 404, 429, 503, 504, contention, arrêt et perte de source au dernier bloc. Mesurer délais, nombre d’appels, mémoire et espace temporaire. Arrêt si boucle sans progrès, succès partiel ou verrou natif traversant une attente asynchrone. Retour par fermeture de l’admission des fenêtres. Distinguer d’une part une clé et une portée identiques mais un intervalle modifié (409 de conflit, calcul initial reprenable), d’autre part un corps identique après changement d’une version de règles ou de provenance (409 de version, reprise invalidée, nouvelle soumission exigée).

### P7 · Réparer les horoscopes

#### P7-T1 · Identifier les instants et leur contexte

High · A02, A03 · Application · Dépend de P6-T4 · Scope budget 6 pour les deux constructeurs et le chargement commun.
Alléger `O/builders.rs` en séparant `O/builders/+daily.rs` et `O/builders/+period.rs`. Dans `O/application/horoscope_service.rs`, `O/contracts.rs` et `DB/horoscope_repository.rs`, charger une fois thème valide, cuspides, corps autorisés, paramètres de créneaux, règles et lieu. Vérifier dates, codes, instants, bornes du plan, fuseaux et décalages avant indexation.
**V10** · Deux créneaux homonymes fusionnés → rejet des doublons, dont 04 h/12 h, stabilité après permutation et refus d’un ID périmé. Tester lacune et répétition liées à l’heure légale. Arrêt sur collision. Retour des deux constructeurs ensemble.

#### P7-T2 · Calculer un ensemble complet par instant

High · A02 · Domaine · Dépend de P7-T1 · Scope budget 3.
Dans `C/astrology/{transits,aspects}.rs` et `C/domain/chart_facts.rs`, établir chaque position indexée par code et instant, son secteur natal, sa cible éventuelle et le secteur de celle-ci. Énumérer séparément les paires du ciel sans doublon et les transits orientés. Appliquer D1 et D3.
**V10** · Un objet arbitraire → trois positions sur les fixtures actuelles, toutes les paires admissibles vérifiées avec un calcul témoin indépendant, collection vide sans aspect. Retirer un corps requis doit donner une erreur de données. Arrêt sur cible synthétique. Retour du calcul commun.

#### P7-T3 · Rendre le quotidien et la semaine indépendants de l’ordre

High · A02 · Produits · Dépend de P7-T2 · Scope budget 3.
Dans `O/{daily,period,contracts}.rs`, alimenter les deux vues par faits identifiés. Renseigner `moon_context` uniquement avec la Lune. Supprimer le choix par premier, dernier ou indice et les faux aspects vers une tonalité. Appliquer le tri de lecture après le calcul. Remplacer les anciens tests qui certifient une substitution.
**V10** · 0/3 et 2/7 → XII à 09/15/21 h UTC et au midi gratuit, 7/7 signes lunaires de B à midi Paris, carré Mars I vers Uranus XI le 7 à 10 h UTC. Inverser dates, corps et cibles. Arrêt si les faits diffèrent après remise en ordre. Retour groupé des deux vues.

#### P7-T4 · Remplir la géométrie locale Premium

High · A03 · Produit et calcul temporaire · Dépend de P7-T3 · Scope budget 3.
Dans `O/application/horoscope_service.rs`, `C/application/transient_chart.rs` et `O/daily.rs`, exiger le lieu demandé, le système résolu et les douze instants du profil. Construire `local_chart`, secteurs locaux, angles et activations réelles, avec absence explicite si aucune paire admise.
**V10** · Deux 500 → deux 200 conformes. Comparer les 24 créneaux à Swiss, les règles d’activation à une énumération distincte, vérifier que les longitudes géocentriques et le natal restent fixes. Tester lieu absent, autre système et latitude incompatible. Arrêt si le lieu natal est substitué. Retour en suspendant la capacité touchée.

### P8 · Livrer une vue de calcul contrôlable

#### P8-T1 · Sérialiser les faits avant la sélection éditoriale

High · A01, A04, A08 · Application · Dépend de P7-T4 · Scope budget 8, un agrégat partagé et les adaptateurs de lecture.
Définir `C/engine/+facts.rs` et la déclaration associée. Adapter `C/engine/{response,application/runtime_facade_service}.rs`, `N/payload/build/mod.rs`, `S/{payload,response}.rs` et l’assembleur de projection. Exposer `facts` versionné suivant D5, avec dictionnaire minimal autonome, entrées et unités, géométrie, règles, poids et toutes les relations. Distinguer une liste vide, un fait non applicable et un fait incertain. Permettre l’accès aux faits même si la projection échoue.
**V11** · Sélection seule → 100 % des faits retenus par le profil et zéro référence orpheline, même en compact. Comparer au calcul témoin, à la persistance et à la relecture, puis refaire le rapprochement sans SQL côté client. Arrêt sur plafond éditorial en amont. Retour au contrat précédent isolé.

#### P8-T2 · Versionner requêtes, résultats et progression

High · A06, A08, A10 · Contrats · Dépend de P8-T1 · Scope budget 15, les quatre couples requête/réponse, leurs schémas communs, le registre et les liaisons HTTP forment un graphe unique.
Créer dans `contracts/calculator/` les successeurs des enveloppes natales complète et simplifiée et des horoscopes quotidien et période, le schéma commun de faits et celui de progression. Inscrire les versions dans `contracts/versions.json`, `contracts/calculator/openapi.yaml`, `H/{schema_registry,routes,auth}.rs`. Préserver les projections inchangées si conformes. Si une projection doit évoluer, versionner aussi son schéma et son lecteur dans le même candidat avec réévaluation du budget. Vérifier réponses strictes, route interne `/v1/internal/calculations/natal/facts` et parité des deux familles de chemins existantes.
**V11** · Schémas sans école ni variations → requêtes explicites, réponses 200/202 disjointes, anciennes entrées identifiées, accès sans droit refusé. Tester reconnaissance et progression après redémarrage. Arrêt si un 202 valide un schéma final. Retour atomique du registre et du routeur.

#### P8-T3 · Aligner les capacités, les erreurs et la CLI

High · A07, A08, A10 · Interface · Dépend de P8-T2 · Scope budget 8 pour la même décision de capacité dans trois surfaces.
Aligner `H/{routes,error,reference_status}.rs`, `C/{main,bootstrap/cli,engine/env,engine/request,shared/error}.rs`. Séparer validité JSON et prise en charge effective. Publier les capacités réelles y compris sans Swiss. CLI, ajouter `--facts`, `ASTRAL_ASTROLOGY_PROFILE` et bornes explicites, conserver `ASTRAL_TIME_PRECISION`, gérer les reprises et rendre uniquement le résultat terminal sur stdout. Prévoir un moyen de reprendre avec la clé et le secret d’origine sans les imprimer.
**V04, V11** · CLI et API divergentes → même résultat B, mêmes conventions et causes d’échec. `synastry` structurellement reconnaissable doit échouer au contrôle de capacité et au calcul sans écriture. Vérifier codes de sortie, stderr et aide. Arrêt sur capacité faussement annoncée. Retour conjoint de l’annonce et du chemin exposé.

### P9 · Migrer les clients en une seule bascule

#### P9-T1 · Raccorder le natal public

High · A06, A08, A09, A10 · Passerelle · Dépend de P8-T3 · Scope budget 13 pour les types de transport partagés, les schémas et les douze points d’entrée.
Dans `contracts/{common,public}/`, `astral_contracts/src/{common,natal}.rs` et `G/{contracts,routes,clients,ports,natal,error}.rs`, transmettre profil, précision, variantes et en-têtes de reprise. Renvoyer les faits au demandeur dans la réponse appropriée, y compris `inspect`. 202 reste une progression. Sur thème complet incertain fournir le résultat structuré et le statut sans génération. Sur simplifié autoriser au plus les affirmations stables prévues.
**V12** · Choix perdu → 12 parcours (full/simplified × free/basic/premium × normal/inspect) par école, contrôles d’erreur, refus croisé, secret absent des journaux, variantes lisibles. Arrêt sur donnée manquante ou périmée. Retour coordonné P9, sans publication isolée.

#### P9-T2 · Adapter les consommateurs d’horoscopes

High · A02, A03, A10 · Passerelle et application · Dépend de P9-T1 · Scope budget 16, les deux chaînes de validation et leurs schémas doivent accepter les mêmes faits.
Cibler `G/{clients,horoscope}.rs`, `L/application/horoscope/{daily,period}/`, en particulier `public_request.rs`, `calculation_request.rs`, validateurs et construction de preuves, et les schémas concernés sous `contracts/llm/horoscope*`. Distinguer preuve complète, sélection et texte. Préserver le profil et les coordonnées après traversée de chaque adaptateur.
**V12, V13** · Bloc 13a. Hypothèse d’un seul fait → six parcours avec les bons codes, champs locaux, ciel courant distinct et refus d’un profil contraire. Rejouer B et les permutations avec générateur factice. Arrêt sur filtre destructif. Retour coordonné P9.

#### P9-T3 · Protéger les soumissions et les résultats des jobs

High · A06, A08, A10 · Intégration · Dépend de P9-T2 · Scope budget 19 pour catalogue, modèles et autorisation d’un job.
Mettre à niveau `json_db/llm_integration_services.json`, les schémas de jobs sous `contracts/llm/`, `L/api/{api_contracts,auth,integration_routes,routes}.rs`, `L/domain/integration.rs` et `L/application/{engine_reading,astro_fact_extractor,simplified_reading,integration_job_validator,integration_job_result}.rs`. Ajouter les colonnes requises dans `astral_llm/crates/astral_llm_infra/sql/llm_jobs.sql` avant usage. Vérifier les droits à la création, à la déduplication et à chaque lecture selon D6. Dans `L/infra/{job_persistence,canonical_json_hash}.rs`, migrer dès cette tâche l’identité, les insertions, la recherche par portée et les lectures par ID. Remplacer l’unicité actuelle `(tenant_id, idempotency_key)` pour les nouveaux jobs par une unicité sur portée authentifiée complète et clé. Préserver les lignes antérieures dans leur espace propre. Appliquer le contrôle supplémentaire du secret sur clé partagée dès la première soumission. Ne conserver que son empreinte et vérifier les lectures concurrentes. Pour ces jobs protégés, déclarer `supports_mercure=false` au catalogue et ne jamais publier sur le hub partagé. Vérifier le garde existant de `L/worker/main.rs` et le point de sortie `L/infra/mercure_publisher.rs`. La consultation authentifiée du statut reste disponible. Ne rien modifier pour les autres services.
**V13** · Bloc 13b. Même tenant et clé partagée insuffisamment discriminants → deux demandeurs strictement isolés à toutes les étapes. Tester refus de secret manquant ou différent, répétition légitime, nouvelle école et sortie ancienne version. Le refus croisé, l’unicité en concurrence et l’absence de notification doivent réussir avant P9-T4. Arrêt sur fuite ou collision. Retour par gel des nouveaux jobs et séparation des générations.

#### P9-T4 · Empêcher qu’un ancien worker écrase la reprise

High · A06, A08, A10 · Worker et infrastructure · Dépend de P9-T3 · Scope budget 8, le protocole de possession exige la même révision des requêtes et du worker.
Adapter `L/infra/{job_persistence,calculator_client}.rs`, `L/application/integration_job_executor.rs`, `L/worker/{main,calculator_port}.rs` et le modèle et SQL de job. Par prise, réserver un jeton monotone, renouveler avant expiration, traiter un seul bloc avec identité interne distincte. Sur 202 rendre le job continuable sans pénalité. Conditionner en transaction chaque mutation à la possession valide. Pour un service autorisant les notifications, émettre uniquement depuis l’issue confirmée. Maintenir l’interdiction de publication pour les jobs protégés de P9-T3.
**V13** · Bloc 13c. Écriture sur ID seul → un seul état terminal. Simuler crash entre deux commits, deux workers, échéance dépassée, reprise et retour du premier. Aucune publication tardive, aucun appel de génération pour les fenêtres en jobs, même simplifiées. Arrêt sur état écrasé ou répétition incohérente. Retour après drainage ou isolation des jobs candidats.

#### P9-T5 · Basculer le catalogue et retirer les chemins remplacés

High · A10 · Intégration et maintenance · Dépend de P9-T4 · Scope budget 14 fichiers d’exécution pour la bascule unique, hors scripts de recette, plus les exemples et tests recensés par V14.
Inventorier les consommateurs actifs avant retrait. Synchroniser `contracts/{versions.json,README.md,integration/examples/}`, `docs/integration_api_{contract,guide}.md`, `scripts/manage_integration_services.ps1` et les scénarios actifs de `scripts/` et `tests/`. Mettre à jour uniquement les références réellement utilisées, y compris `tests/service_test_ui/service-test-ui.js`. Remplacer les anciennes émissions, conserver le refus explicite d’une version retirée. Supprimer les neuf alias dépréciés de `C/lib.rs` après inventaire, migrer les usages et remplacer `tests/deprecated_root_alias_compat_tests.rs` par un contrôle de chemins canoniques dans `tests/refactor_governance_tests.rs` avec manifeste adapté. Aligner la documentation des deux railguards sur cette surface sans y ajouter de règle. Prendre en charge l’étape finale de V02 dans `scripts/{docker_bootstrap,docker_update_integration_stack}.ps1` et le contrôle de version aux démarrages concernés (`H/reference_status.rs` et `L/infra/persistence.rs`). Confier au même exécuteur la réservation des identifiants en cas de retour décrite en V16, et la tester à blanc avant bascule.
**V14** · Rejouer aussi V13 complet sur la bascule. Neuf alias et contrats antérieurs émis → zéro alias et zéro appel actif dépassé. Vérifier le catalogue effectivement servi, les exemples et la compilation de tous les clients. Arrêt si un consommateur manque, si un fichier gelé est requis ou si le drainage est incomplet. Retour de toute la génération selon D6.

### P10 · Qualifier la version intégrée

#### P10-T1 · Mesurer l’exactitude avec des références distinctes

High · A01 à A09 · Tests · Dépend de P9-T5 · Scope budget 0 fichier produit.
Installer les vecteurs documentés et le comparateur dans `tests/fixtures/calculation/`, `tests/common/` et `tests/calculation_accuracy_tests.rs`. Rejouer les deux écoles avec les références de la section 7, sur les deux cibles. Conserver les résultats chiffrés dans la documentation de la vague, par cas et par famille, avec maxima et erreurs de catégorie.
**V15** · Matrice finale AC01, AC05 et AC08 détaillée ci-dessous. Trois instants JPL → tous les instants du corpus chiffré vérifiés, aucune erreur catégorielle ni écart hors seuil inexpliqué. Arrêt sur source invérifiable, résultat sauté ou tolérance dépassée. Retour à la tâche propriétaire, sans réécrire l’attendu pour le faire passer.

#### P10-T2 · Répéter installation, mise à niveau et retour arrière

High · A01 à A10 · Validation et exploitation · Dépend de P10-T1 · Scope budget 0 fichier produit.
Sur copies isolées, rejouer démarrage depuis zéro, montée de version, reprise des erreurs, drainage, bascule puis retour selon D6. Vérifier `docker-compose.yml` et `docker/*/Dockerfile` en lecture, versions réellement servies, échanges API, passerelle, jobs, CLI et données conservées. Tester les ID retirés avant et après création de nouveaux thèmes sur l’ancienne génération restaurée selon V16, sans collision ni exposition d’une nouvelle donnée.
**V16** · Preuves fragmentaires → toutes les rubriques AC01–10 attestées et zéro réserve obligatoire. Arrêt avant ouverture si la séparation des générations échoue. Retour en isolant le candidat, en préservant ses écritures et en maintenant l’admission fermée si nécessaire.

## 7. Verification Matrix

**Mode d’emploi.** Depuis la racine en PowerShell, exécuter chaque commande citée séparément et contrôler son code de sortie. Propriétaire de la preuve ciblée, l’exécutant du lot. Pour la validation croisée, un validateur indépendant reprend la révision exacte. Coût prévisionnel par campagne après compilation, court pour une suite locale ciblée, moyen pour PostgreSQL et tests HTTP, élevé pour les deux plateformes, fenêtres exhaustives ou reconstruction des images. Mesurer les durées réelles. Ces classes ne sont pas un engagement de performance.

Les cibles marquées + dans la colonne contrôle sont **à créer** en `tests/<nom>.rs` et à enregistrer par `[[test]]` dans le `Cargo.toml` de la crate de la commande. Ajouter les sous-cas dès leur tâche, sans dépendre d’une API encore non livrée. Pour les étapes internes, appeler les ports candidats, puis rejouer les mêmes cas en HTTP dès P8. Les commandes indiquées sans + dans les blocs sont les commandes cibles complètes.

| Contrôle | Commande ou observation | Provenance | Résultat et tâches | Coût |
|---|---|---|---|---|
| V00 | `git status --short --branch`, `git rev-parse HEAD`, `git diff --stat eb61f86..HEAD`, `docker compose ls --all --filter name=astral` | Observed | Base connue, différences explicables. P1–P10 | Court |
| V01 | Bloc 1 et revue de la carte des responsabilités | Source inferred | Compilation, gouvernance, chemins et budget. Toutes les tâches | Court à moyen |
| V02 | Bloc 2, +`calculation_bootstrap_tests`, protocole DB ci-dessous | Source inferred | Ordre, FK, migration sans destruction. P1-T1/T2, P2-T1, P4-T1, P5-T1, P6-T3, P9-T3/T4/T5, P10-T2 | Moyen |
| V03 | Bloc 3 et comptage des réponses et rôles | Repo docs | Conformité et indisponibilité provoquée. P1-T2/T3 | Moyen |
| V04 | Bloc 4, échantillon B puis comparaison JSON normalisée | Source inferred | Modes et erreurs CLI alignés. P1-T4, P8-T3 | Moyen |
| V05 | Bloc 5, +`calculation_profiles_tests` | Source inferred | Profil, défauts, seuils et incompatibilités. P2 | Moyen |
| V06 | Bloc 6, +`calculation_ephemeris_tests` | Source inferred | Temps, fichiers, drapeaux et frontières D2. P3 | Moyen |
| V07 | Bloc 7, +`calculation_geometry_tests` | Source inferred | États par paire, cuspides et contributions. P4 | Moyen |
| V08 | Bloc 8, +`calculation_replay_tests` | Source inferred | Transactions, reprise et refus d’anciens ID. P5 | Moyen |
| V09 | Bloc 9, +`calculation_windows_tests` | Source inferred | Dates, fenêtres, progression, refus et concurrence. P6 et P8 | Élevé |
| V10 | Bloc 10, +`calculation_horoscope_tests` | Source inferred | Quotidien, période et géométrie locale. P7 | Moyen |
| V11 | Bloc 11, +`calculation_facts_tests` | Source inferred | Faits, schémas, routes, autorisations, capacités. P8 | Moyen |
| V12 | Bloc 12 et décompte des 18 routes | Source inferred | Passerelle, parcours exacts et incertains. P9-T1/T2 | Moyen |
| V13 | Bloc 13, +`calculation_jobs_tests` et protocole jobs | Source inferred | Services, vraie persistance, concurrence et confidentialité. P9-T2/T3/T4/T5 | Élevé |
| V14 | Bloc 14, inventaire de chaque résultat et comparaison des versions en service | Source inferred | Aucun émetteur obsolète. P9-T5 | Moyen |
| V15 | Bloc 15, +`calculation_accuracy_tests` et protocoles numérique et Linux | Source inferred, Placeholder pour les chemins locaux Linux | Résultats, maxima et classifications sur les deux cibles. P10-T1 | Élevé |
| V16 | Bloc 16 et protocole de bascule sur copies, réexécution V01–V15 | Repo docs pour la commande, Source inferred pour la répétition | Recette sans saut et retour sûr. P10-T2 | Élevé |

### Commandes cibles

```powershell
# 1
git diff --check
cargo check --locked --workspace --all-targets
cargo test --locked -p astral_calculator --test refactor_governance_tests --test refactor_governance_runtime_tests --test refactor_governance_review_tests

# 2
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test calculation_bootstrap_tests -- --test-threads=1

# 3
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test projection_label_catalog_tests
cargo test --locked -p astral_calculator_http --test astral_calculator_http_tests

# 4 · Session isolée avec DATABASE_URL et ASTRAL_EPHEMERIS_PATH vérifiés
$env:ASTRAL_BIRTH_DATE = '2000-01-01'
$env:ASTRAL_BIRTH_TIME = '12:00:00'
$env:ASTRAL_BIRTH_TIMEZONE = 'UTC'
$env:ASTRAL_LATITUDE_DEG = '48.8566'
$env:ASTRAL_LONGITUDE_DEG = '2.3522'
$env:ASTRAL_HOUSE_SYSTEM = 'placidus'
$env:ASTRAL_TIME_PRECISION = 'exact'
$env:ASTRAL_OUTPUT_LANGUAGE = 'fr'
$env:ASTRAL_PROJECTION_LEVEL = 'expert'
# Variable de profil prévue à partir du contrat candidat
$env:ASTRAL_ASTROLOGY_PROFILE = 'traditional'
cargo run --locked -p astral_calculator --features swisseph-engine -- --engine
cargo test --locked -p astral_calculator --no-default-features --test main_tests
# À partir de P8, répéter aussi avec modern
cargo run --locked -p astral_calculator --features swisseph-engine -- --facts

# 5
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test calculation_profiles_tests --test calculation_reference_loader_tests
# 6
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test calculation_ephemeris_tests --test swisseph_smoke_tests --test simplified_natal_tests -- --test-threads=1
# 7
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test calculation_geometry_tests --test aspects_tests --test dignities_tests --test signals_tests --test payload_tests
# 8
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test calculation_replay_tests --test idempotency_tests --test natal_reuse_policy_tests -- --test-threads=1
# 9
cargo test --locked -p astral_calculator_http --test calculation_windows_tests -- --test-threads=1
# 10
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test horoscope_builders_tests --test transient_chart_tests
cargo test --locked -p astral_calculator_http --test calculation_horoscope_tests --test astral_calculator_http_tests -- --test-threads=1
# 11
cargo test --locked -p astral_calculator_http --test calculation_facts_tests --test astral_calculator_http_unit_regression_tests -- --test-threads=1
# 12
cargo test --locked -p astral_gateway --test gateway_natal_v2_tests --test gateway_horoscope_v2_tests --test gateway_schema_tests --test gateway_route_surface_tests
# 13a · P9-T2, adaptateurs d’horoscope seulement
cargo test --locked -p astral_llm_api --test horoscope_tests -- --test-threads=1
# 13b · P9-T3, créer et enregistrer ici la suite de jobs et les cas de portée
cargo test --locked -p astral_llm_api --test integration_services_tests --test integration_jobs_tests --test calculation_jobs_tests -- --test-threads=1
# 13c · P9-T4, ajouter les courses entre workers, répéter le tout, puis valider le catalogue en P9-T5
cargo test --locked -p astral_llm_api --test contracts_publish_tests --test integration_services_tests --test integration_jobs_tests --test horoscope_tests --test calculation_jobs_tests -- --test-threads=1
# 14
git grep -n -E 'astro_engine_(request|response)_v1|astro_simplified_natal_(request|response)_v1|horoscope_(period_)?calculation_(request|response)' -- astral_calculator astral_calculator_http astral_gateway astral_llm contracts scripts tests json_db
cargo check --locked --workspace --all-targets
# 15
cargo test --release --locked -p astral_calculator_http --test calculation_accuracy_tests -- --test-threads=1
# 16
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" -p astral_calculator_http -p astral_time_window --no-fail-fast -- --test-threads=1
```

### Protocoles pour interpréter les commandes

**Base et témoins.** Avant V02, lire `C:\Users\cyril\.codex\agent-rules\DOCKER_PLAN_CLOSURE_RULES.md`. Créer une recette locale dédiée et inventorier dès création projet, conteneurs, ports locaux, réseaux, images, volumes et fichiers. Vérifier label, hôte, port et `SELECT current_database(), current_schema()` avant toute mutation. Fournir `DATABASE_URL` et `ASTRAL_EPHEMERIS_PATH` explicitement, sans solution de repli vers le Compose de travail. Utiliser PostgreSQL 18 sur deux bases vides distinctes, puis une copie avec données historiques synthétiques. Ne jamais diriger l’import à suppression de tables vers la copie de mise à niveau. Sous P1, contrôler 155 tables importées, 1 599 lignes et 218 FK, plus les cinq profils, en tenant compte des ajouts documentés dès P1-T2. Pour la suite comparer à l’inventaire attendu de la révision, ligne par ligne pour les catalogues sensibles. Les tests de migration peuvent charger le SQL produit par la fonction de génération existante, via connexion explicite à la seule cible isolée. Une suite de tests dédiée doit échouer en l’absence de ses dépendances. Les processus qui simulent un fichier manquant utilisent des copies temporaires, jamais les originaux.

**Application des migrations V02.** P1-T1 possède l’exécuteur. Chaque tâche modifiant une donnée canonique ou un schéma fournit dans son budget le delta correspondant sous `DB/migrations/` pour le calculateur ou `astral_llm/crates/astral_llm_infra/sql/` pour les jobs. L’exécuteur prend une cible obligatoire et une révision attendue. Sur base vide, installer les prérequis puis la version complète. Sur copie existante, contrôler la version de départ, geler l’admission et drainer les traitements, puis faire exécuter par une seule session `psql` avec arrêt sur erreur une transaction sous verrou de migration. Ordre cumulatif des deltas applicables au candidat, libellés P1, profils P2, phases P4, persistance P5, fenêtres P6, portée et possession des jobs P9. Appliquer les changements de catalogue depuis les données versionnées de cette révision, y compris les contrats d’intégration. Contrôler données, contraintes et références croisées avant de marquer la révision complète et de valider la transaction. En cas d’erreur revenir entièrement à l’état initial sans démarrer les nouveaux lecteurs. Rejouer la même cible doit être sans effet. Tester le chemin propre à chaque lot dès livraison de son delta.

P9-T5 vérifie l’application réelle en recette. Interdire toute resynchronisation du catalogue par une ancienne configuration ou par le chargement automatique de `L/infra/persistence.rs`. Vérifier après redémarrage les contrats de service, les 24 domiciles et les versions moteur, catalogue et SQL lues par les processus. Garder l’admission fermée si une seule version diverge. Le script de gestion des services ne doit pas servir de substitut à la migration. Ce protocole concerne les cibles isolées du mandat. Toute intervention sur une autre cible conserve ses règles d’autorisation.

**Cohortes et références numériques.** Dès P1, avant P1-T2, reconstruire sur le moteur de base et sa propre recette les identifiants des 93 paires orientées, quatre exactes, 114 aspects aux angles et 96 maisons dominantes. Versionner comme données de test les entrées, les clés métier et les mesures de référence, sans figer les réponses erronées ni dépendre d’un ancien service. Contrôler les témoins historiques séparément de la sélection courante. Sur les nouveaux profils, calculer indépendamment l’ensemble complet des paires admissibles à partir des 14 positions, appliquer les exclusions structurelles et les règles de D1, puis comparer les ensembles dans les deux sens. Aucun quota de 852 aspects ni de 22 pour B. Pour les phases, contrôler le signe de variation de la distance à ±60 s et affiner autour des stations et passages à l’exact. Vérifier Mercure à Paris le 01/04/2024 à 21:14:30, 22:14:30 et 23:14:30 UTC, les huit secteurs lunaires, la secte autour du lever et coucher et les mouvements sur les 320 occurrences.

**Recette intégrée de P10-T1 sous V15.** Pour chacune des deux écoles sur la version finale, faire les 32 demandes A–H × P/W/E/O en expert, exiger 32 réponses HTTP 200 conformes puis 32 relectures conformes par école. Refaire C et E aux quatre niveaux et le témoin sans conjonction. Contrôler dans les deux séries la sémantique du rendu, les 384 maîtrises de maison par école, dont la cohorte historique de 96, les 64 placements MC/FC par école et tous les liens de preuves. Vérifier les 93/4/114 états de référence hors du filtre des nouveaux profils puis chaque paire actuellement retenue. Comparer les résultats HTTP réels entre plateformes après exclusion des seuls identifiants d’exécution et horodatages techniques.

Pour V15, étendre les trois instants JPL aux huit de l’audit et aux quatre instants modernes du 01/01/1980, 29/02/1992, 01/01/2017 et 21/06/2026 à 12 h UTC. Soit 120 comparaisons corps/instant, indépendamment des répétitions par système ou école. Conserver paramètres, époque, unités, version, date d’extraction et données numériques utiles dans les fixtures. Reprendre [les paramètres Horizons de l’audit](audit-calcul-astrologique.md) et la [définition de la grandeur 31](https://ssd.jpl.nasa.gov/horizons/manual.html). Aligner les échelles de temps, notamment pour G avant 1972. N’envoyer aucune naissance client. Comparer les coordonnées apparentes écliptiques de date au géocentre par distance circulaire en longitude et absolue en latitude, en secondes d’arc. Contrôler séparément sur A–H, pour chaque école, les 320 positions, 128 angles et 384 cuspides. Employer les définitions de [domification Swiss](https://www.astro.com/swisseph/swisseph.htm) et des vecteurs de temps sidéral apparent et d’obliquité vraie [IAU SOFA](https://www.iausofa.org/current-software) au même couple UT1/TT. Rejouer la géométrie décrite dans l’audit sans rappeler la routine de maisons pour l’attendu. Documenter modèle de nutation et équinoxe. Objectifs proposés de 1″ par coordonnée, angle et cuspide. Parité d’intégration Swiss proposée de 1″ pour la hauteur géométrique et 1″/jour pour la vitesse. Comparer les catégories sans tolérance, expliquer les frontières avant clôture. Les contrôles hors période moderne portent sur le modèle et la couverture déclarés.

**Exécution Linux de V06, V15 et V16.** Lancer les tests dans un conteneur de recette du même type que l’étage de construction. Depuis PowerShell, préparer `$SourceRecette`, répertoire absolu des seuls fichiers de la révision avec ses tests et fixtures, `$EpheRecette`, répertoire absolu des copies Swiss, et `$ReseauRecette`, réseau Docker vérifié. Transmettre uniquement le `DATABASE_URL` de recette résoluble par le nom interne du conteneur PostgreSQL. Exemple V15 de provenance `Source inferred`, paramètres locaux `Placeholder` à résoudre par l’exécutant avant usage.

```powershell
docker run --rm --platform linux/amd64 --network $ReseauRecette --mount "type=bind,source=$SourceRecette,target=/app,readonly" --mount "type=bind,source=$EpheRecette,target=/ephe,readonly" --workdir /app --env DATABASE_URL --env ASTRAL_EPHEMERIS_PATH=/ephe --env CARGO_TARGET_DIR=/tmp/target rust:1.95-bookworm cargo test --release --locked -p astral_calculator_http --test calculation_accuracy_tests -- --test-threads=1
```

Pour V06 et V16 substituer à la commande Cargo du conteneur les commandes exactes des blocs 6 et 16. Monter en plus les seuls répertoires temporaires de recette nécessaires en écriture. Pour les contrôles HTTP en réseau de V16, utiliser les images finales Bookworm du candidat et exécuter les scripts PowerShell côté hôte. Aucun outil de compilation requis dans les images finales.

**Contrats, jobs et retour.** En P9-T1, V12 couvre d’abord le natal, avec les cas horoscope de la révision existante. P9-T2 ajoute les six horoscopes candidats et exécute uniquement 13a de V13. P9-T3 crée la suite de jobs en 13b et exige les contrôles d’accès et de notifications. P9-T4 ajoute les cas de possession et de course en 13c. P9-T5 reprend V12 et V13 en entier, avec contrôle du catalogue réellement servi, avant activation. V12–V14 incluent les constructeurs publics et les adaptateurs réels. Compléter le repérage textuel par le catalogue SQL et les références dynamiques. Examiner `scripts/docker_compose_smoke.ps1`, `scripts/test_horoscope_*`, `scripts/test_natal_from_birth_e2e.ps1`, `scripts/test_natal_simplified_calculator.ps1`, `scripts/lib/simplified_natal_assertions.ps1`, `tests/e2e_real/` et l’interface de test. Utiliser un fournisseur factice instrumenté et des clés de recette, aucun appel payant. Sur deux workers réels de recette, introduire des points d’arrêt de test autour de l’écriture de progression et de l’échéance du jeton. Compter les appels, mutations et notifications au lieu de se fier au dernier statut. Contrôler les deux périodes d’expiration avec une horloge maîtrisée. V13 doit également connecter un abonné de recette non autorisé au hub Mercure du Compose isolé avant soumission. Démontrer que l’abonnement reçoit une notification de contrôle sans donnée privée, puis qu’il ne reçoit pour les jobs protégés ni sujet, ni identifiant, ni statut, ni fait. Confirmer côté émetteur zéro envoi pour ces jobs, sur succès comme sur erreur. Vérifier que le catalogue servi annonce la désactivation pour ces services et que le propriétaire légitime reçoit toujours l’issue par consultation authentifiée.

V16 exige une installation propre du candidat, une montée de version sans réimport de la copie peuplée, puis la répétition sur copies isolées de la procédure D6. Drainer les jobs avant la bascule simulée, garder chaque génération séparée, comparer les thèmes et résultats conservés, les schémas et les versions exposées par les processus effectivement lancés. Rejouer une demande de chaque famille à travers le réseau local de recette. Ne pas utiliser une ancienne image ni une simple réponse de santé comme preuve de la version courante. Les deux plateformes doivent satisfaire les mêmes critères. Si l’une manque, indiquer NOT RUN et garder la qualification ouverte.

**Réservation des ID lors du retour V16.** Avant de retirer une génération, bloquer ses écritures et terminer les transactions. Relever sur les deux bases les plus grands `astral_chart_calculations.id` et plafonds déjà alloués ou réservés des séquences d’identité. Conserver le maximum intergénérations dans l’état opérationnel de migration. Sur la copie restaurée, déconnecter les anciens producteurs afin de vider leurs réservations, réinitialiser sous verrou la prochaine valeur strictement au-dessus du maximum et interdire la réinsertion d’un ID de la plage retirée. Réappliquer la réserve lors de chaque transition ultérieure. Vérifier la marge du type entier. Si borne ou exclusion non garantie, ne pas rouvrir. Rejouer au minimum les premier et dernier ID de la génération retirée avant et après création sur la copie d’un nombre de nouvelles naissances dépassant la taille de la plage de test. Chaque accès aux ID retirés doit échouer, les nouveaux ID fonctionner, les thèmes antérieurs rester disponibles.

## 8. Decision Gates

| Gate | Status | Bloque | Question et recommandation | Vérification |
|---|---|---|---|---|
| G0 · Exécution | Blocking | Code P1 et suivants | Le porteur a-t-il demandé l’implémentation du périmètre concerné ? Ce document couvre la préparation | Mandat explicite et révision relue avant intervention |
| G1 · Conventions | Defaultable | Toute divergence avec D1–D3 | Retenir les priorités, seuils et phases proposés. Toute autre convention modifie les résultats | Consigner la version effective et rejouer V05–V07. Les trois décisions du porteur restent acquises |
| G2 · Précision | Validation | Clôture de P3 et P10 | Source et tolérances démontrées ? Retenir 1″ sur le corpus aligné | V06 seul en P3 sur les témoins locaux alignés. V15 et V16 en P10 pour la qualification étendue, sans élargir les seuils |
| G3 · Charge des fenêtres | Validation | Clôture de P6 et P9 | Une prise avance-t-elle réellement sous délai ? Commencer avec le budget D6 et mesurer | V09, V13, interruption, isolation, reprise et absence de succès partiel |
| G4 · Bascule | Validation | Activation P9 et diffusion | Les consommateurs et le retour sont-ils prêts ? Préférer une bascule coordonnée | V11–V14 puis répétition de D6 avant activation. Aucune diffusion avant V16 et accord de cible |

**Revue et clôture.** Le contrat a reçu le verdict indépendant CLEAN par `revue_conception` sur `ff4afde`. Revue initiale `42dc79a`, DES-01 à 06. Première correction `85dc14a`, DES-01 à 05 fermés, DES-06 à 09 à traiter. Deuxième correction `ff4afde`, tous fermés. Le verdict PLANS porte sur la révision Git exacte du présent fichier et est communiqué séparément pour éviter de modifier le candidat relu.

Pour chaque future vague, décrire les changements dans `BASIC_PAYLOAD_IMPLEMENTATION.md` et les invariants, commandes et liens dans `docs/BASIC_PAYLOAD_IMPLEMENTATION.md`. Deux revues liées dans `docs/reviews/astral_calculator_refactor/` et `docs/reviews/astral_calculator_refactor_feature_boundaries/`, avec états `Statut: closed` et `Aucun finding ouvert` uniquement après verdict indépendant. Au plus quatre cycles correction et nouvelle revue par livrable, y compris au quatrième. Arrêter dès CLEAN. Sinon conserver les réserves et solliciter l’arbitrage. Limite de dix tâches et dix fichiers de rapport par lot. Git uniquement sur `main`, sans push. Après chaque commit, vérifier et aligner la composition de développement effective selon `AGENTS.md`, sans toucher aux données persistantes ni confondre recette et développement. Après réalisation intégrale, succès des contrôles et revue finale CLEAN, nettoyer uniquement les ressources exclusivement dédiées à la recette selon les règles citées en section 7.

## 9. Out of Scope

**Do not do.** Aucune réécriture générale du moteur, technologie supplémentaire, nouvelle école, ajout de corps, de progressions, d’aspects mineurs ou de synastrie. Aucun appel de fournisseur réel, changement du périmètre éditorial Premium Plus gelé, restauration d’anciennes routes synchrones retirées ou refonte de l’interface. Aucun nettoyage de code hors des chemins remplacés. Aucune certification universelle, diffusion externe, production ou mutation de données partagées. Les clients hors dépôt nécessiteront confirmation de leur migration avant diffusion.

## 10. Final Self-Check

| Contrôle documentaire | Résultat | Preuve |
|---|---|---|
| Contenu réel et rubriques dans l’ordre | Pass | En-tête puis sections 1 à 11 |
| Couverture bidirectionnelle | Pass | A01–A10, AC du contrat, tâches et V00–V16 |
| Tâches exécutables et retour | Pass | 10 lots, 33 tâches, priorité, propriétaire, chemins, dépendance, méthode, recette et repli |
| Invariants, mesures et arrêts | Pass | Section 5 et ligne de mesure de chaque tâche |
| Budgets et architecture | Pass | Plafonds explicites, exceptions atomiques à justifier, dépendances contrôlées |
| Tests, commandes et provenance | Pass | Racine `tests/`, manifestes, matrice et protocoles, aucune recette produit annoncée exécutée |
| Portée et décisions | Pass | Chemins relatifs, ajouts identifiés, choix utilisateur, conditions d’exécution et exclusions |

## 11. Implementation Agent Prompt

Après autorisation explicite, lire `docs/cadrage/plan-corrections-calcul-astrologique.md`, le contrat et l’audit liés. Commencer par P1 et exécuter V00. Préserver toutes les modifications étrangères. Travailler sur `main` dans les seuls chemins du lot autorisé. Établir la base de recette isolée et les témoins avant la première modification de comportement. Appliquer P1-T1 à P1-T4 dans l’ordre, vérifier V01 à V04 et rejouer la suite V16 du calculateur. Comparer C, E et les témoins à la relecture. Documenter les mesures et faire revoir la révision. Ne pas entamer un lot dépendant tant que son préalable reste ouvert. Ne pas publier ni pousser.
