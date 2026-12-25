Avancée — Plan documentaire en huit tâches pour accélérer les thèmes natals sans heure.
Blocage — Les gains restent à mesurer. La cadence de reprise interdit certaines cibles proposées.
Décision — Conserver les cinq minutes et l’exactitude à la seconde. Aucun développement autorisé par ce plan.

# Optimisation des fenêtres natales

## Périmètre et budget

L’utilisateur local doit pouvoir consulter un thème complet ou simplifié fidèle dans les cinq minutes, sans saisir une heure fictive. Afficher la progression confirmée, permettre l’arrêt du suivi et préserver la saisie en cas d’expiration sans afficher de faits partiels. L’acceptation antérieure d’une recette incomplète explique le constat initial. Elle ne vaut pas réussite nominale.

Base moteur Git **7123a18**, [contrat des calculs](contrat-corrections-calcul-astrologique.md) A06, AC06, AC08 et AC10, [plan antérieur](plan-corrections-calcul-astrologique.md) V09 et reprise, [règles du dépôt](../../AGENTS.md). Interface sœur calculation_interface **9fb11b7**, docs/recette.md, scripts/windows.mjs et apps/web/src. Les adaptations hors contrat ou hors dépôt sont des options séparées.

Recette antérieure sur données synthétiques, 12 mars 1990, Europe/Paris, 45,75° N et 4,85° E, profil moderne, référence 2, Placidus, tropical géocentrique. Derniers curseurs confirmés avant expiration relevés en session. Les journaux temporaires ont été supprimés. Reproduire en T1.

| Produit | Instants confirmés sur 86 400 | Débit sur 300 s | Durée extrapolée | Gain global requis |
|---|---:|---:|---:|---:|
| Complet | 12 600 (14,6 %) | 42/s | 34 min 17 s | × 6,86 |
| Simplifié | 13 500 (15,6 %) | 45/s | 32 min | × 6,40 |

Extrapolation à débit constant, reprises incluses, sans compter le bloc non confirmé. Ces valeurs ne mesurent ni le débit CPU ni une durée d’achèvement. Le facteur × 10 est une hypothèse de dimensionnement.

Le [résolveur civil](../../astral_calculator/src/application/chart_context.rs#L327) couvre la journée locale, également pour une estimation sans intervalle. Compter les secondes UTC admissibles de chaque segment, début inclus et fin exclue. Sans fuseau, conserver l’union des instants possibles, même disjointe. La cible de délai vise le parcours local avec fuseau. Le parcours moteur sans fuseau reste soumis à l’exactitude et à la reprise.

Le [plafond](../../astral_calculator/src/application/window_calculation.rs#L485) est de 900 instants ou un quart du délai HTTP moteur par bloc, au premier seuil atteint. Le client attend 2 s après chaque 202 dans application/client.ts et le serveur refuse une reprise avant 1,9 s dans app/api/calculate/route.ts. Ces attentes se recouvrent. Le délai global de 300 s côté page et serveur diffère du délai HTTP moteur.

| Journée locale | Instants | Blocs minimum | Pauses programmées au minimum | Solde sur 300 s |
|---|---:|---:|---:|---:|
| 23 h | 82 800 | 92 | 182 s | 118 s |
| 24 h | 86 400 | 96 | 190 s | 110 s |
| 25 h | 90 000 | 100 | 198 s | 102 s |

Arrondir le nombre d’instants divisé par 900 à l’entier supérieur. Compter une pause de moins que de blocs. Le solde couvre calcul, files, réseau, stockage et rendu. Sur 24 h, il faut au moins 786 instants/s hors pauses, sur 25 h au moins 883, avant les autres coûts. Pour 240 s sur 24 h, il reste 50 s, soit 1 728 instants/s. Réduire les blocs accroît le nombre de reprises. Avec les pauses actuelles, 180 s pour le complet et même 120 s pour le simplifié sont impossibles sur 24 h.

## Diagnostic à vérifier

- [Boucle de progression](../../astral_calculator/src/application/window_calculation/progress.rs#L110) et [observation](../../astral_calculator/src/features/natal/application/natal_calculation_service.rs#L164) — chaque seconde déclenche positions, mouvement, aspects, géométrie et agrégation. Pas de SQL par seconde. Le coût dominant reste inconnu.
- [Calcul avec lieu](../../astral_calculator/src/astrology/ephemeris.rs#L267), [sessions](../../astral_calculator/src/astrology/swisseph_runtime.rs#L34) et [fermeture native](../../astral_calculator/src/astrology/swisseph_runtime/native.rs#L384) — deux sessions successives par instant, soit 172 800 cycles potentiels sur 24 h hors contrôles. Le verrou global protège l’état natif.
- [Agrégateur](../../astral_calculator/src/astrology/uncertainty.rs#L228) — un échantillon est fusionné par seconde. Distinguer les contrôles natifs par instant des [lectures de provenance](../../astral_calculator/src/application/chart_context.rs#L440) aux frontières de bloc. Le [simplifié](../../astral_calculator/src/application/window_calculation/progress.rs#L148) présente les signes après la synthèse commune et conserve les faits complets.

## Huit tâches ordonnées

Chaque ligne désigne le responsable technique futur. Comparer chaque changement seul à la base puis au candidat cumulé. Écarter toute piste sans gain reproductible ou avec une divergence inexpliquée.

| ID et responsable | Prérequis | Travail et condition de sortie |
|---|---|---|
| T1 · Validation et architecture | Base propre et recette autorisée | Profiler selon le protocole ci-dessous. Vérifier un premier parcours de 120 instants puis produire une référence exhaustive jusqu’au 200 sur banc isolé hors délai UI, sans changer l’interface. Classer les coûts avant toute optimisation. |
| T2 · Adaptateur Swiss | T1 | Comparer sessions actuelles et réutilisation par petits groupes bornés dans un bloc. Garder acquisition, configuration, changement d’observateur, copie des valeurs et fermeture sur le même thread sous verrou, même en erreur. Relâcher entre groupes. Vérifier alternance géocentrique et locale, équité et absence de contamination entre lieux. |
| T3 · Application et HTTP | T2 évaluée | Distinguer durée de possession du verrou, bloc transactionnel et reprise HTTP. Mesurer une cible indicative de 5 à 15 s par bloc si compatible avec les deux plafonds et le budget global. Favoriser les blocs pleins quand les pauses dominent. Vérifier progression stricte et reprise après interruption. Chiffrer séparément l’option interface. |
| T4 · Calcul natal et domaine | T3 évaluée | Préparer les index immuables par profil, objets, aspects et références. Réutiliser les allocations coûteuses. Garder dynamiques les positions, maisons, mouvements et conditions dépendant de l’instant. Vérifier changements de profil, zone et lieu. |
| T5 · Produit simplifié | T4 | Relier chaque opération à ses sorties exigées. Retirer uniquement les doublons prouvés. Comparer intégralement facts et simplified, fiabilité, alternatives, avertissements et orbes. Si tout est nécessaire, conserver le chemin commun et justifier la décision. |
| T6 · Agrégation et PostgreSQL | T5 évaluée | Comparer échantillons actuels et mise à jour directe des séries. Réduire copies et sérialisations mesurées. Préserver extrema, déroulement des angles, lacunes, ordre et fusion des seuls états adjacents égaux. Mesurer mémoire, octets et latence par bloc. Vérifier restauration et [écriture atomique](../../astral_calculator/src/infra/db/window_repository.rs#L405) sans SQL par instant. |
| T7 · Architecture Rust, conditionnelle | T6 et budget recalculé | Si le CPU hors Swiss limite encore le débit, évaluer des segments bornés en parallèle hors verrou, avec capacité limitée, annulation et fusion chronologique déterministe. Comparer un et plusieurs cœurs à ressources fixées. Si le verrou ou les pauses dominent, différer le parallélisme et documenter la limite. |
| T8 · Validation et revue indépendante | T1 à T6 évaluées, décision T7 consignée | Rejouer la matrice sur le candidat final. Rapporter séparément équivalence, délai utilisateur, concurrence et reproductibilité. Corriger puis faire relire chaque révision, quatre cycles maximum. Exiger CLEAN et les contrôles requis avant clôture technique. |

## Protocole de mesure et de réception

**T1 — Mesures appariées.** Construire en release la base et le candidat depuis Git. Fixer matériel, cœurs et mémoire Docker, versions Rust et Swiss, profils, référentiel PostgreSQL 009, éphémérides se-2026a et données synthétiques. Isoler les ressources et les inventorier selon les règles de recette. Comparer Windows et Linux, puis sous Docker Desktop le montage Windows et une copie Linux identique, à paramètres constants. Ne modifier ni le moteur en service ni ses données. Distinguer premier appel après redémarrage applicatif et appels chauds sur de nouvelles demandes, sans réutiliser un résultat terminé. Documenter séparément le cache système.

Chronométrer de façon monotone le clic jusqu’à l’affichage exploitable, puis séparément le temps moteur jusqu’au dernier bloc confirmé. Relever les durées par bloc, curseur, attentes HTTP, admission, verrou, sessions natives, positions par corps, maisons, aspects, géométrie, agrégation, préparation, contrôles de sources, sérialisation et PostgreSQL. Relever CPU, mémoire maximale, allocations et octets persistés. Distinguer temps inclusifs et exclusifs. Ne journaliser ni naissance réelle, ni corps de requête, ni secret. Pour chaque cas de délai, proposer trois essais à froid applicatif et cinq à chaud par version en alternant les versions. Publier effectif, médiane, maximum et expirations sans les exclure. Si les écarts sont du même ordre que la dispersion, répéter avant de conclure.

**T8 — Objectifs proposés en secondes, du clic au résultat.** Comparer la médiane de chaque série à la cible et chaque observation au maximum proposé. Seule la limite globale de 300 s est déjà arbitrée. Toute expiration reste un échec nominal. Un résultat sous 300 s mais au-dessus des objectifs proposés doit être signalé séparément.

| Cas | Cible | Maximum proposé |
|---|---:|---:|
| Exact | 1 | 3 |
| Estimation ± 1 min | 2 | 5 |
| Estimation ± 15 min | 5 | 15 |
| Estimation ± 1 h | 15 | 30 |
| Simplifié sans heure | 60 | 120 |
| Complet sans heure | 180 | 240 |

- **Fidélité** — Croiser les deux produits et les profils traditionnel et moderne. Reprendre le cas initial et les 29 mars et 25 octobre 2026 à Paris. Vérifier 23, 24 et 25 h, heure inexistante ou double, estimation sans bornes, fuseau absent, intervalles disjoints, franchissement de 0°, changement de signe, maison, mouvement, aspect et horizon. Inclure événements d’une seconde, extrema et frontières de blocs. Comparer au parcours exhaustif chaque seconde admissible, états, mesures, inconnues, intervalles, provenance et JSON métier final. Aucune seconde omise ou doublée. Exiger égalité des faits et bornes, sans tolérance numérique nouvelle. Isoler uniquement les identifiants techniques variables documentés. Vérifier exact, CLI, faits, jobs et six prévisions.
- **Sources** — À chaque seconde vérifier fichiers, drapeaux, couverture et dépendances Terre, Soleil et Lune avant que l’appel natif suivant ne remplace les métadonnées. Refuser toute substitution. Tester la perte ou le remplacement du fichier même déjà ouvert au dernier instant. Maintenir les contrôles de versions et provenance avant réservation et avant confirmation. Invalider en cas de rupture de continuité, y compris au redémarrage.
- **Reprise et sécurité** — Conserver identité, secret, chemin et corps, versions et priorité des erreurs. Un 202 ne publie que le curseur confirmé en base. Rejouer le bloc non confirmé après panne. Vérifier secret invalide, arrêt, double reprise, réponse tardive, concurrence de deux workers, quotas et saturation. Tester notamment 403, 409, 410, 429, 503, 504 et 404 après purge. Aucune publication partielle, aucun résultat par un ancien détenteur, aucun rendu ni génération. Le 200 exige une couverture complète. Mesurer les appels exacts concurrents et l’attente du verrou face à la base.
- **Reproduction** — Étendre les tests racine [fenêtres](../../tests/calculation_windows_tests.rs), [journées longues](../../tests/calculation_windows_long_tests.rs), [HTTP](../../tests/calculation_windows_http.rs), [séries](../../tests/calculation_windows_series.rs) et [stockage](../../tests/calculation_windows_storage.rs). Respecter le [garde de base isolée](../../tests/calculation_windows_guard.rs), les référentiels importés et les éphémérides réelles. Depuis la racine, exécuter `cargo test --locked --release -p astral_calculator_http --test calculation_windows_tests --test calculation_windows_long_tests`. Conserver le [cas de 50 h sans lieu ni zone](../../tests/calculation_windows_long_http.rs#L47) et ses assertions sous politique fixe. Compléter par les suites applicables du dépôt, format, lint et parcours réels de l’interface isolée. Documenter toute future réalisation et ses revues selon AGENTS.md.

## Recette comparative et continuité entre versions

**T1 et T8 · Déploiement de chaque paire.** Le script scripts/prepare.ps1 de l’interface 9fb11b7 exige 7123a18. Il ne qualifie pas un autre commit. Lors de la réalisation autorisée, préparer dans l’espace de recette du moteur deux contextes propres matérialisés depuis Git, chacun avec les dossiers frères calculation_interface (même révision 9fb11b7) et astral_calculation (base puis SHA candidat). Exclure les sorties locales, fournir les mêmes éphémérides en lecture seule et vérifier chaque révision avant construction. Depuis le dossier interface de chaque contexte, reproduire explicitement les étapes suivantes sans modifier le script ni le dépôt frère.

1. Comparer tous les schémas embarqués et références transitives aux sources calculator et llm du moteur choisi. Arrêter la paire si les contrats diffèrent. Fixer la même image web et les mêmes dépendances. Utiliser compose.qa.yaml avec un nom de projet distinct par version, en série sur 127.0.0.1:13102 libéré entre essais. Aucune sortie fournisseur. Conserver les volumes strictement séparés hors test de transition.
2. Démarrer PostgreSQL vide. Vérifier la révision 009, importer puis vérifier avec scripts/import_json_db_to_postgres.py du moteur choisi et les paramètres de la base isolée. Construire calc et prep depuis ce contexte. Contrôler les identifiants des images réellement exécutées face aux constructions de chaque SHA, les montages, les sondes, /v1/contracts et /v1/reference/status avant chronométrage. Écarter toute mesure non attribuable. Inventorier puis nettoyer les ressources dédiées selon les consignes communes.
3. **Parcours navigateur « Journée sans heure » à prévoir en T8.** scripts/windows.mjs est un diagnostic HTTP acceptant l’expiration et tests/journeys.spec.ts ne valide pas les journées entières. Avec Playwright, pour chacun des deux produits, des deux profils et des trois dates de Paris indiquées plus haut, sélectionner le lieu identique, la précision inconnue et vérifier l’absence d’heure transmise. Horodater clic, envois, retours 202 et curseurs, 200 du calculateur et rendu effectif. Exiger avant 300 s un statut complete, le compte attendu de secondes, le tableau visible et la concordance avec le JSON et la référence. Vérifier les onglets sans recalcul. Classer séparément les témoins d’arrêt volontaire et d’expiration forcée avec absence de résultat partiel ou tardif, saisie intacte et relance explicite. Ne jamais comptabiliser ces témoins comme succès nominal.

**T6 et T8 · Transition base vers candidat.** Conserver par défaut format et sémantique de l’agrégat. Pour chaque produit, créer sur la base de recette une fenêtre confirmée en cours et une terminée. Remplacer uniquement le calculateur par le candidat sur cette même base isolée, avec sources et références inchangées. Reprendre sous la même identité avec le même corps, la même clé et le même secret. Si versions et format sont inchangés, prouver la [restauration stricte](../../astral_calculator/src/application/window_calculation/progress.rs#L65), le contrôle du digest, la continuité du curseur et la restitution finale identique sans double comptage. Tester aussi le rejet sans publication d’un agrégat altéré. Si la représentation ou sa sémantique devient incompatible, changer explicitement la [version d’agrégation](../../astral_calculator/src/application/window_calculation.rs#L326) avant livraison. Pour toute divergence de version, exiger avant désérialisation l’invalidation, HTTP 409 WINDOW_VERSION_CHANGED et une nouvelle soumission explicite, y compris pour un résultat terminé. Interdire toute réinterprétation silencieuse ou erreur 500 liée à une incompatibilité prévisible.

## Décisions conditionnelles et limites

**Reprises.** Si les pauses empêchent les objectifs, soumettre au porteur une évolution coordonnée du client et de sa garde serveur dans calculation_interface. Viser moins de 10 s cumulées d’attente artificielle avec reprise immédiate ou courte après 202 confirmé, une seule requête en vol et recul sur saturation. Maintenir cinq minutes, arrêt manuel et absence de renvoi automatique après échec indéterminé. Mesurer charge et refus. À défaut de mandat distinct, garder les temporisations et publier le plafond réalisable du moteur seul.

**Hors périmètre.** Dépasser 900 instants par bloc, modifier le contrat de progression ou retirer des faits du simplifié exige une révision préalable du design. Si Swiss demeure limitant, comparer ultérieurement des processus Rust isolés après décision d’architecture. La recherche directe d’événements reste différée jusqu’à démonstration de couverture des transitions brèves, extrema, agrégats continus et contrôles de sources à chaque seconde. Aucun échantillonnage grossier, cache de provenance non vérifié ou retrait du verrou global dans ce plan.
