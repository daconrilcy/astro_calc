Avancée — Plan documentaire en neuf tâches, fondé sur la révision fe206c7.
Blocage — Aucune implémentation autorisée à ce stade. Le futur emplacement extérieur reste à autoriser.
Décision — Un seul projet autonome pour les appels et réponses des fournisseurs. Quatre responsabilités métier étanches dans Astral.

# Plan d’extraction de llm_engine

## 1. Synthèse de l’audit

[Audit et conventions de chemins](audit-llm-engine.md). Le graphe P → D → K → T rend le déplacement brut impossible sans embarquer Astral. Les dix appels métier convergent vers A/provider_router.rs. La séparation se fait à cet endroit. Une prestation peut demander zéro, une ou plusieurs générations. Une génération peut conduire à plusieurs tentatives décidées par Astral.

## 2. Vérification de la base

Base exacte fe206c7e9ede3f94c23e0711a82408373a18c464, main. Avant chaque tâche comparer les chemins concernés depuis cette base avec git diff et git status, relire AGENTS.md et le railguard. Rejouer V0. Si un site, un contrat ou une dépendance change, réviser la carte et les scénarios concernés avant de déplacer le code. Les documents ne valident aucune modification exécutable. Le workspace imbriqué ne constitue pas une référence verte.

## 3. Cible et hypothèses

### Propriété et sens des échanges

| Responsable | Entrée et sortie | Interdits |
|---|---|---|
| Contrats Astral, K et contracts/ | Une route et des paramètres autorisés identifient la prestation, la variante, le niveau et la version. Définir les données, états, erreurs et formats publics et internes. | Aucun appel, modèle, secret, prompt exécutable ou accès SQL. Aucun contrat universel de prestation. |
| Orchestrateur Astral, G/orchestration et cas d’usage de jobs existants | Résoudre la prestation, les droits et sa politique depuis les références Astral. Choisir les calculs, la stratégie de rédaction et les étapes permises. Assembler calcul, lecture, explications et état public. | Aucune construction de messages, aucun décodage fournisseur, aucune formule astrologique. |
| Calcul Astral, C et H | Requête de calcul typée → faits, progression, incertitude et projections contractuelles actuelles. | Aucun accès au moteur LLM, aucune décision éditoriale. |
| Prompts et interprétation Astral, A/interpretation | Faits, langue, profil et stratégie → sélection de preuves, liste ordonnée de prompts, exécution via un port, validation, corrections, agrégation des chapitres et synthèse. Retourner une lecture typée ou un échec métier. | Aucun accès HTTP fournisseur, choix de prestation, reprise de job ou sérialisation de la réponse front. |
| Adaptateur technique Astral, A/llm_access | Traduire la demande interne, appliquer politiques, modèle, budget, secours et circuit. Convertir les réponses, erreurs et usages. Injecter les ports d’audit. | Aucun texte éditorial ni calcul. Seul consommateur de production du moteur dans Astral, hors assemblage si indispensable. |
| llm_engine | Un fournisseur et modèle déjà sélectionnés, messages prêts, options et schéma éventuel → une tentative, texte, JSON éventuel, statut, usage disponible et erreur technique. | Aucune référence Astral, agrégation, relance autonome, politique produit, lecture de .env, stockage ou serveur. |

Les dossiers indiqués après G et A sont des **cibles internes**, pas des dépôts. Les routes actuelles restent les façades. Un module privé avec exports limités suffit pour isoler une responsabilité. Contrôler les imports entre dossiers à chaque revue. Les deux binaires composent les dépendances, les adaptateurs I assurent SQL et Mercure. Partager les décisions pures entre traitements HTTP et différés lorsqu’elles sont réellement communes. Ne jamais faire dépendre le worker de la Gateway HTTP.

Exemple natal complet : le contrat identifie la variante et le niveau. L’orchestrateur valide et demande le calcul, puis choisit inspection, progression, restitution sans lecture ou interprétation selon l’état. Le module de prompts détermine les messages de chaque chapitre et réunit les textes. L’orchestrateur joint cette lecture au calcul. Exemple horoscope : construire la requête daily ou period à partir du contrat Astral avant calcul, transmettre ensuite les faits au rédacteur. Aucun modèle ne choisit les calculs à réaliser.

### Dossier autonome proposé

`C:\dev\llm_engine` serait un dépôt Cargo indépendant. Son src/ contiendrait uniquement les modules de contrat technique, transport, adaptateurs OpenAI, Anthropic et Mistral, décodage et erreurs. tests/ hébergerait les doubles et fixtures synthétiques. Stocker le contexte produit uniquement côté appelant. Distinguer une réponse HTTP invalide d’un texte valable qui ne satisfait pas le schéma métier. Un JSON récupéré par extraction permissive doit être identifiable. Le moteur ne doit ni inventer des valeurs ni solliciter un second appel pour le corriger.

## 4. Traçabilité

| Constat | Tâches | Preuve attendue |
|---|---|---|
| F1, F2 | 1–3, 5 | Graphe autonome et simulation Astral conservée |
| F3, F4 | 4–5, 8 | Une tentative par invocation, politiques testées au bon niveau |
| F5 | 3, 6 | JSON et qualité éditoriale contrôlés séparément |
| F6 | 6–7 | Même prestation, mêmes calculs et états publics |
| F7 | 4–6, 8 | Usages, traces, confidentialité et erreurs préservés |
| F8 | 2, 5, 9 | Build depuis sources versionnées sur les deux cibles |
| F9 | 1, 6, 9 | Tests externalisés, aucune dérive éditoriale |

## 5. Séquence

1. Stabilisation, tâche 1. Dix sites couverts par des scénarios nommés, trois adaptateurs protégés. Arrêt si une référence manque.
2. Autonomie, tâches 2 puis 3. Quatre crates locaux dans la fermeture de P aujourd’hui, zéro crate Astral dans le nouveau projet, y compris les tests. Arrêt si le consommateur neutre requiert une ressource Astral.
3. Raccordement, tâches 4 puis 5. Un seul accès de production par le port technique. Arrêt si un ancien adaptateur reste actif ou si Docker exige un chemin privé hôte.
4. Cloisonnement, tâches 6 et 7 après 5, puis 8. Zéro appel direct au fournisseur dans les modules métier. Arrêt sur changement observable de contrat ou de consommation non expliqué.
5. Validation, tâche 9 après toutes les autres. Aucun chemin d’exécution remplacé encore utilisé. Conserver les fonctionnalités actives.

## 6. Tâches détaillées

Chaque tâche est une unité de travail bornée au périmètre indiqué. Exiger une révision compilable à son terme. Si un déplacement nécessite plusieurs changements indissociables, les intégrer ensemble avant de publier le candidat. Retour arrière par réversion ciblée des seuls commits du lot, dans l’ordre inverse des dépendances, sans réinitialiser les travaux tiers ni les données. Ne pas conserver deux implémentations actives pour faciliter ce retour.

### 1 — Protéger les parcours existants · priorité haute

Prérequis V0. Mesurer sur serveur local le corps Mistral de bout en bout et distinguer un appel explicite du transport des échanges HTTP automatiques de reqwest (redirection et reprise réseau contrôlées). Aucun nouveau retry applicatif. Budget limité aux fixtures et cibles de tests Astral. Partir de tests/openai_provider_adapter_tests.rs, anthropic_mistral_provider_adapter_tests.rs, prompt_golden_tests.rs, gateway_* et des scénarios API. Associer chaque site de l’audit à un scénario, dont les corrections daily et period, explications indisponibles, inspection, progression, incertitude et synthèse. Relever ordre, nombre de requêtes, modèle, schéma, agrégat et usages à partir de doubles locaux. Neutraliser identifiants et temps variables. V1–V2. Accepter dix sites sur dix et trois adaptateurs sur trois sans secret ni facture. Sinon compléter les fixtures. Retour limité aux tests ajoutés.

Inclure explicitement les quatre chemins de A/integration_job_executor.rs en V4 : descripteurs daily et period, from_payload avec explications et sans recalcul, simplified et full avec retour anticipé sur progression ou incertitude. Vérifier zéro génération sur ces retours, puis le résultat unifié en cas de calcul prêt. Rejouer après 7 et 8.

### 2 — Définir le contrat du moteur · priorité haute

Après 1 et autorisation extérieure. Budget limité au manifeste autonome, interface, types et tests de contrat. Reprendre P/provider_trait.rs, types.rs et les seuls éléments nécessaires de D/provider.rs, model_capability.rs et token_usage.rs. Représenter les rôles, modèle, options, timeout, schéma, texte, JSON facultatif, cause de fin si disponible, compteurs facultatifs et erreur typée avec statut HTTP. Séparer absence de mesure et valeur zéro. Garder prix, profils, seuils et GenerationError applicative dans Astral. V3. Refuser toute dépendance Astral, même de développement. Retour au commit initial du nouveau projet, Astral inchangé.

### 3 — Extraire les protocoles et la lecture des réponses · priorité haute

Après 2. Budget limité aux trois adaptateurs, P/http.rs, response_json.rs, partie pure de A/provider_schema_compiler.rs et tests techniques. Garder la validation des capacités sélectionnées dans Astral, reproduire la forme HTTP observée en tâche 1, y compris les niveaux d’encapsulation actuels. Préserver les différences de rôles, enveloppes, sorties structurées et compteurs. Distinguer refus, troncature et contenu absent si le fournisseur les signale. Tester serveur local, 401, 429, 5xx, JSON entouré de texte, JSON invalide, texte libre, absence d’usage, réponse partielle et expiration. Compter une invocation du transport par tentative logique. Vérifier séparément le nombre de requêtes réseau par scénario par rapport à la référence de 1. Aucun secret ou corps brut dans les erreurs affichées. V3 avec consommateur neutre hors workspace Astral. Retour à 2 si une fixture diverge.

Protéger OpenAI store=false, les deux chemins de lecture du texte, le cas raisonnement seul et les compteurs entrée, cache, sortie et raisonnement. Préserver le motif technique de réponse incomplète et son repli null dans les diagnostics daily et period. Pour Mistral comparer la requête HTTP complète depuis le compilateur de schéma jusqu’au faux serveur, y compris les niveaux d’enveloppe. Toute correction de comportement constaté est distincte du déplacement.

### 4 — Isoler la politique Astral · priorité haute

Après 3. Budget limité à A/provider_router.rs, provider_factory.rs, provider_circuit_breaker.rs, model_capability_registry.rs, reasoning_generation.rs et ports de trace. Définir le port interne d’une tentative et isoler la sélection avant appel. Ne pas faire traverser ModelRouteContext, FallbackPolicy, PrivacyPolicy ou SharedReadingPersistence. Garder la compilation canonique et les réserves de tokens dans Astral. Distinguer le rendu demandé, le fournisseur effectivement utilisé et l’index de tentative. Conserver le refus de secours inter-fournisseur non autorisé. V2 et tests ciblés de doubles. À ce stade seul le fournisseur existant est branché. Retour au routeur précédent.

Préserver séparément trois sorties. La réponse technique expose le résultat normalisé. La capture diagnostique contrôlée par Astral doit pouvoir recevoir le provider_metadata entier pour A/raw_provider_trace.rs:101–115, en conservant RawProviderTraceSettings (activé hors production par défaut, désactivé en production). Aucun stockage automatique par le moteur. Les logs usuels ne reçoivent ni corps brut ni secret. L’erreur typée garde le code fournisseur et le détail nécessaire à A/provider_router.rs:311–358 dans un canal distinct de son affichage. Tester deux HTTP 400, invalid_json_schema → SchemaValidationFailed et invalid_request_error sans marqueur de schéma → InvalidInput. Comparer les erreurs publiques et les détails d’audit aux références, tester capture activée puis désactivée avec données synthétiques, aucune fuite dans les logs courants.

### 5 — Raccorder et retirer P · priorité haute

Après 4 et disponibilité d’une source versionnée. Budget limité à l’adaptateur Astral, anciens fournisseurs, injection API/W, support de test, manifestes, verrous et construction. Brancher le moteur via A/llm_access. Déplacer le simulateur astrologique dans Astral, préserver le mode fake opérationnel. Adapter les imports de tests, y compris tests/calculation_support/Cargo.toml, tests/calculation_jobs et tests/fake_provider_chapter. Transférer les tests de protocole et conserver les tests de traduction côté Astral. Sortir le smoke réel de P sans l’exécuter. Supprimer P, ses exports et toutes ses références dans les deux manifestes et les consommateurs. Maintenir le manifeste imbriqué et son exclusion du worker, corriger la résolution de son verrou sans mise à niveau générale, actualiser astral_llm/README.md et astral_llm/RAILGUARD.md. Vérifier depuis la racine avec `cargo test --locked -p astral_calculator --test refactor_governance_tests` (cible déclarée) et rejouer la résolution secondaire de l’audit avec astral_llm_api après retrait de P. V0 adapté, V2–V5. Arrêt si un binaire contourne le port. Retour atomique des sources, manifestes et verrous de cette tâche.

### 6 — Regrouper les prompts et agréger les lectures · priorité haute

Après 5. Budget limité aux dix sites, A/prompt_compiler.rs, prompt_trace.rs, text_reprocessing_service_adapter.rs, modules de preuves, qualité et agrégation concernés. Organiser A/interpretation en préparation, génération et assemblage. Les prompts v1 restent versionnés dans Astral. Recevoir les résultats par le port interne, associer chaque réponse à son étape et agréger dans l’ordre attendu même si les retours sont désordonnés. Tester chapitre absent, doublon, sortie invalide, explication facultative et correction autorisée. Aucune nouvelle règle éditoriale. Ne pas modifier le périmètre Premium Plus gelé sans arbitrage si un changement de comportement est nécessaire. V2, V4. Exiger mêmes messages et sorties sur fixtures. Retour au découpage de 5.

### 7 — Isoler les décisions de prestation · priorité haute

Après 5. Budget limité à K, G/natal.rs, G/horoscope.rs, G/ports.rs, routes et constructeurs de requête horoscope ainsi qu’aux appels correspondants des jobs. Extraire les décisions pures des handlers. Mettre les structures d’échange nécessaires dans K sans dépendance vers C. Laisser les conversions concrètes aux adaptateurs. Sortir les deux imports directs de C des rédacteurs horoscope. Conserver les endpoints internes encore consommateurs, déléguer à une seule construction puis retirer les anciens chemins devenus sans usage. Garder les projections publiées dans C. Vérifier toutes les variantes V2, les états dégradés, le refus des combinaisons invalides avant appel et l’absence de lancement en inspection. V2, V4. Retour groupé routes et consommateurs si un schéma change.

### 8 — Vérifier les reprises et la confidentialité · priorité haute

Après 6 et 7. Budget limité à G/clients.rs, A/llm_access, I/payload_redaction.rs, traces, persistance et tests de reprise. Simuler timeout avant et après acceptation, indisponibilité, bascule interdite, expiration de bail et livraison répétée du même job. Distinguer rejeu HTTP, reprise fournisseur et correction éditoriale. Corréler les tentatives au run et à l’étape, vérifier absence de consommation fictive et absence de données brutes dans les journaux techniques. V2, V4. Si les politiques actuelles permettent un doublon non maîtrisé, documenter le scénario et obtenir une décision avant de modifier la sémantique de reprise. Retour aux politiques protégées par 1.

### 9 — Prouver l’autonomie et clore · priorité haute

Après 8. Budget limité aux contrôles, suppression des références mortes et documentation d’implémentation prescrite par AGENTS.md. V0–V5 selon le candidat final. Compiler le moteur seul puis un consommateur Rust minimal avec messages sans astrologie, hors arborescence Astral, sans DB, serveur Astral, fichier .env ou fournisseur réel. Vérifier les quatre images depuis la révision et le fonctionnement du worker. Documenter les résultats et les limites dans BASIC_PAYLOAD_IMPLEMENTATION.md selon les conventions du dépôt. Revue indépendante et corrections jusqu’à CLEAN selon le mandat. En cas d’échec, laisser la livraison ouverte et rétablir le dernier ensemble cohérent des deux projets par Git.

## 7. Matrice de vérification

Commandes à exécuter dans le futur mandat. Seules les inspections de dépendances indiquées dans l’audit ont été jouées. Tous les contrôles avec services doivent utiliser la recette isolée du candidat, sans clé réelle ni sortie réseau vers un fournisseur.

| Réf. | Contrôle et provenance | Résultat requis |
|---|---|---|
| V0 | Commandes Cargo observées dans l’audit. Après retrait de P, remplacer sa cible par llm_engine dans son dépôt. Compléter par `cargo tree --locked -e all` et `git grep -n astral_llm_providers -- '*Cargo.toml' '*.rs'` déduits des manifestes. | Zéro crate Astral côté moteur, aucune référence active à P après 5. |
| V1 | Cibles Cargo observées, avant retrait de P : `cargo test --locked -p astral_llm_providers --test openai_provider_adapter_tests --test anthropic_mistral_provider_adapter_tests`. | Les trois protocoles sont couverts. Après transfert utiliser V3. |
| V2 | D’après les manifestes, `cargo test --locked -p astral_gateway` et `cargo test --locked -p astral_llm_api --test prompt_golden_tests --test contracts_publish_tests --test horoscope_tests --test astral_llm_editorial_fixtures --test astral_llm_provider_catalog_tests`. | Contrats, variantes, ordonnancement, messages et politiques identiques, sans appel payant. |
| V3 | Proposé dans le dépôt autonome puis dans le consommateur de test disposant de son verrou : `cargo test --locked`, `cargo tree --locked -e all`, `cargo check --locked --all-targets`. | Builds natifs Windows et Linux, zéro ressource Astral, une invocation du transport par tentative logique et même trafic local que la référence. |
| V4 | D’après AGENTS.md et les manifestes, `cargo test --locked -p astral_llm_api --test integration_jobs_tests --test calculation_jobs_tests --test prompt_trace_persistence_tests --test astral_llm_interpretation_profile_tests --test astral_llm_evidence_planner_tests`, `cargo test --locked -p astral_calculator` et `cargo test --locked --workspace` en environnement isolé fake après contrôle des cibles réseau. Exécuter aussi `cargo test --locked -p astral_llm_application --test integration_job_executor_tests` et `cargo test --locked -p astral_llm_api --test prompt_trace_persistence_tests -- --ignored` (cibles vérifiées), uniquement avec DATABASE_URL de recette dédiée et schéma PostgreSQL isolé. Ne jamais étendre --ignored à une autre cible. | Les trois tests de trace doivent réellement réussir. Jobs, calculs, audit et profils préservés. Un test ignoré ou sans prérequis ne prouve rien. |
| V5 | Recette proposée à partir des quatre Dockerfiles et de Compose. Construire depuis les seules révisions, isoler ports, noms, DB, volumes et réseau selon les règles Docker. Vérifier readiness, calcul, rendu fake, état du job et résultat final. | Aucun chemin hôte implicite, services cohérents, aucune communication fournisseur réelle. Nettoyage ciblé après CLEAN. |

### Mode opératoire V5 à préparer dès la première recette

Commandes proposées pour la future réalisation, non jouées. Depuis une copie de recette dédiée des fichiers suivis du candidat, utiliser un fichier Compose de recette autonome à préparer sous tests/ et un .env local exclusivement fictif dans cette copie, car les scripts importent celui de leur racine. Conserver les Dockerfiles et versions du candidat, les verrous, les contrats, les neuf prompts, les fixtures et les éphémérides requises en lecture seule. Supprimer dans cette configuration les container_name, le réseau global astral_net et les montages de données hôte. Réseau interne et volumes propres au projet, ports loopback libres (proposition 18080, 18081, 18082 et 13000), aucun secret réel. Inscrire les ressources dédiées à leur création selon DOCKER_PLAN_CLOSURE_RULES.md. Un simple -p sur le Compose courant est insuffisant.

1. Préfixe de chaque commande Compose proposé : `docker compose --project-directory . -p astral_llm_recette --env-file .env -f tests/compose.llm-recette.yml`. Vérifier que le nom et les ports sont libres, inspecter `config` sans publier de secrets, arrêter si un nom, montage, réseau ou service désigne le développement. Exécuter `build astral_calculator_http astral_llm_api astral_llm_worker astral_gateway` puis `up -d --wait postgres`.
2. À partir de scripts/docker_bootstrap.ps1:75–77, adapter dans la recette Invoke-CalculationMigrations, puis le chargement du référentiel json_db et Sync-AstralLlmCatalog au seul conteneur PostgreSQL dédié. Alimenter le catalogue depuis les fixtures locales, sans synchronisation fournisseur distante. Préparer les profils et services nécessaires aux deux jobs. Vérifier les lignes et le modèle fake avant démarrage. Aucun bootstrap non paramétré sur la machine de développement.
3. Avec le même préfixe, lancer `up -d --wait` puis `ps`. Vérifier /health/ready sur les trois ports HTTP Astral et la boucle du worker. Depuis la copie de recette, exécuter `./scripts/docker_compose_smoke.ps1 -LlmUrl http://127.0.0.1:18081` et `./scripts/test_integration_jobs_e2e.ps1 -LlmBase http://127.0.0.1:18081` (paramètres observés). Garder la protection fake, sans AllowRealProvider. Vérifier calcul, texte, état terminal, run et absence de doublon pour les jobs complet et simplifié. Rejouer les variantes Gateway V2. Après validation et revue CLEAN, nettoyer uniquement les ressources recensées conformément aux consignes.

Précisions obligatoires pour les trois étapes V5 :

- Étape 1. Les .se1 locaux sous ephe/se-2026a ne font pas partie des sources Git ni du contexte Docker. Seule exception au retrait des montages de données hôte, monter cette entrée locale existante en lecture seule sur /source du service ephemeris_sync sans réseau, selon docker-compose.override.yml:2–31. Rejeter les liens, fichiers absents ou vides. Synchroniser vers un volume calculator_ephemeris neuf propre à la recette, comparer par diff -qr avant et après bascule, exiger service_completed_successfully puis monter le volume sur /app/ephe:ro du calculateur. Ne jamais emprunter le volume de développement.
- Étape 2. Le catalogue normal et config/llm_product_models.conf ne conviennent pas en l’état. Utiliser uniquement des fixtures de recette avec fournisseur fake actif et par défaut, au moins un modèle fake, aucun modèle réel enregistré et affectations de chaque produit au modèle fake. Remplacer les étapes de synchronisation réelle et d’affectation OpenAI dans la copie dédiée. Avant tout job, contrôler GET /v1/providers avec Assert-AstralRecipeFakeProvider (scripts/lib/astral_calculation_recipe.ps1:128–135) et arrêter si une condition échoue.
- Étape 3. Le smoke full vérifie un résultat terminal. Ajouter pour ce contrôle un scénario full distinct avec New-AstralRecipeNatalJob, service natal_basic, une clé Idempotency-Key connue et Invoke-AstralRecipeJob. Comme dans scripts/test_integration_jobs_e2e.ps1:29–41 pour simplified, rejouer POST /v1/jobs avec corps et clé identiques. Pour les deux variantes imposer le même run_id, un seul job logique et aucun incrément des tentatives fake après rejeu. Vérifier également le conflit 409 sur changement de corps à clé constante.

## 8. Décisions avant réalisation

- Aucune écriture extérieure ni création de dépôt dans ce mandat. Confirmer le chemin extérieur et l’autorisation d’implémenter avant 2. La tâche 1 requiert elle aussi un mandat de code.
- Pour 5, préférer une dépendance Git privée épinglée à une révision accessible aux builds autorisés. Sans accès distant autorisé, utiliser une copie versionnée du paquet Cargo local dans le contexte Astral, issue du commit moteur, et vérifier sa provenance. Aucun push implicite. Ne jamais inclure les secrets dans les images.
- Toute modification de schéma public, règle de reprise, comportement Premium Plus gelé ou politique de transfert sort du refactoring à comportement constant. Suspendre uniquement la partie concernée.

## 9. Hors périmètre

Aucune généralisation des contrats astrologiques, migration SQL, nouvelle prestation, interface front, plateforme de plugins, API universelle, nouveau fournisseur ou mise à niveau générale de dépendances. Les données canoniques restent en base Astral.

## 10. Autocontrôle documentaire

Neuf constats reliés aux neuf tâches. Les budgets bornent les responsabilités et chemins indiqués. Chaque tâche comporte ses prérequis, sa vérification, son arrêt et son retour. Les nouvelles cibles de tests sont prévues sous tests/ de leur projet. Les chemins futurs sont distingués des chemins observés. La validation de la réalisation reste entièrement à faire.

## 11. Consigne de reprise

Après autorisation explicite, exécuter uniquement la première tranche du présent plan. Préserver les modifications tierces, appliquer V0, V1, V2 et les contrôles ciblés V4 des parcours différés et des traces, relever les écarts et s’arrêter à la couverture des dix sites et trois protocoles. Ne créer aucun projet extérieur avant l’accord correspondant.
