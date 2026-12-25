Avancée — Dépendances et parcours cartographiés sur fe206c7e9ede3f94c23e0711a82408373a18c464.
Blocage — Le workspace Cargo secondaire échoue en résolution verrouillée hors ligne. La racine fonctionne.
Décision — Extraire uniquement les communications LLM. Conserver toutes les prestations dans Astral.

# Audit des dépendances de llm_engine et des frontières Astral

## 1. Périmètre

Analyse statique de main avant changement. [Plan associé](plan-llm-engine.md). Les chemins courts A, D, P, I, API et W désignent respectivement les src des crates astral_llm_application, domain, providers, infra, api et worker, tous préfixés astral_llm_ sous astral_llm/crates. G désigne astral_gateway/src et C astral_calculator/src. Les références sont relatives à la racine.

Inventaire sur les 415 fichiers Rust de production suivis, manifestes, verrous, imports inter-crates, sites de génération, adaptateurs, routes, scripts, Compose, Dockerfiles, schémas, prompts et dépendances de test. Lecture ciblée des fonctions centrales. Exhaustivité du graphe Cargo limitée aux cibles et options indiquées ci-dessous. Les macros, les configurations dynamiques et les appels indirects nécessitent une recette. Aucun test applicatif, génération réelle, migration ou changement du runtime. Les nombres SQL sont un instantané local, sans garantie sur les autres installations.

## 2. Architecture observée

### Graphe direct complet des dépendances normales déclarées

Chaque ligne indique le nombre de sources de production, les dépendances internes puis externes. T = astral_time_window, K = astral_contracts, H = astral_calculator_http. Le support de test est compté séparément.

| Crate | Fichiers | Internes | Externes |
|---|---:|---|---|
| T | 3 | — | chrono chrono-tz serde thiserror |
| K | 5 | T | chrono chrono-tz schemars serde serde_json |
| C | 188 | K T | async-trait chrono chrono-tz dotenvy hex serde serde_json sha2 sqlx swiss-eph thiserror tokio |
| H | 13 | C | axum chrono jsonschema serde serde_json sqlx tokio tower-http tracing tracing-subscriber uuid |
| G | 13 | K | async-trait axum dotenvy jsonschema reqwest schemars serde serde_json thiserror tokio tower-http tracing tracing-subscriber uuid |
| D | 28 | K | schemars serde serde_json thiserror |
| P | 9 | D | async-trait reqwest secrecy serde serde_json thiserror tokio |
| I | 25 | K D | chrono dotenvy hex jsonschema reqwest secrecy serde serde_json sha2 sqlx thiserror tokio tracing tracing-appender tracing-subscriber uuid |
| A | 116 | C K D I P T | async-trait chrono chrono-tz hex jsonschema regex reqwest schemars secrecy serde serde_json sha2 thiserror tracing uuid |
| API | 11 | K A D I P | axum chrono serde serde_json sqlx tokio tower tower-http tracing uuid |
| W | 4 | A D I P | serde_json sqlx tokio tracing uuid |
| tests/calculation_support | hors production | C H API A D I P | async-trait axum serde_json sqlx tokio |

Dépendances de développement supplémentaires ou redéclarées, selon cargo metadata. C utilise jsonschema. H utilise C, chrono-tz, dotenvy, http-body-util, hyper, reqwest, tower. T utilise jsonschema et serde_json. G utilise calculation_support, serde_json, sqlx, tokio, tower. A utilise serde_json et tokio. D utilise serde_json. P utilise A, D, dotenvy, reqwest, secrecy, serde_json et tokio. API utilise A, D, I, P, W, async-trait, calculation_support, dotenvy, reqwest, schemars, secrecy, serde_json, sha2, sqlx, tokio. Aucun pour les autres. C déclare default, swisseph-engine et test-utils, H default et swisseph-engine. Ne pas importer ces fonctionnalités dans le moteur.

### Résolution reproductible

Commandes exécutées à la racine. Le [verrou](../../Cargo.lock) fixe les versions. Pour obtenir chaque arête, version et répétition, rejouer les arbres avec indentation, sans déduire les dépendances de production de la présence dans le verrou.

- `cargo metadata --locked --offline --format-version 1 --no-deps` pour les déclarations, puis sans --no-deps avec `--filter-platform x86_64-pc-windows-msvc` pour le graphe résolu, 285 paquets incluant le développement.
- `cargo tree --locked --offline -p astral_llm_providers -e normal,build --target x86_64-pc-windows-msvc` puis cible x86_64-unknown-linux-gnu. Comptage distinct par nom et version avec --prefix none et --format '{p}', sans marque de répétition. 111 et 112 paquets respectivement, P inclus. Les quatre locaux sont P → D → K → T. Différence Linux uniquement errno 0.3.14, iana-time-zone 0.1.65 et signal-hook-registry 1.4.8. Windows uniquement windows-link 0.2.1 et windows-sys 0.61.2.
- Les sept dépendances externes directes de P sont async-trait 0.1.89, reqwest 0.12.28, secrecy 0.10.3, serde 1.0.228, serde_json 1.0.150, thiserror 2.0.18 et tokio 1.52.3. Les branches HTTP/TLS reposent notamment sur hyper, rustls, ring et webpki-roots. Vérifier les fonctionnalités propres au futur manifeste sans l’unification du workspace. Chrono, fuseaux et schémas dérivés arrivent aujourd’hui via le domaine et les contrats. Ne pas copier le verrou Astral.
- `cargo tree --locked --offline --manifest-path astral_llm/Cargo.toml -p astral_llm_providers --depth 1` échoue sur wasm-bindgen 0.2.106 requis par swiss-eph contre 0.2.122 sélectionné via getrandom. Le manifeste secondaire liste cinq membres explicites, sans le worker. Le succès de metadata --no-deps ne valide pas cette résolution. Conserver la racine comme référence.

### Flux observés

| Entrée | Chemin et effet à conserver |
|---|---|
| G/routes.rs:41–52 | Natal simplified ou full, free/basic/premium, avec ou sans inspect. G/natal.rs:67–158 résout la politique, appelle le calcul, retourne la progression si nécessaire. Pour le cas qualifié uncertain, pas de lecture. Inspect expose la requête prévue sans lancer la lecture. Sinon préparation des explications tolérant leur indisponibilité, puis génération et assemblage V3. Ne pas déduire le nombre d’appels du nom free. |
| G/routes.rs:53–58 | Horoscope daily ou period, trois niveaux chacun. G/horoscope.rs:100–160 demande au service LLM la construction de la requête de calcul, valide, appelle le calculateur, demande le rendu puis récupère le diagnostic. Les deux fichiers A/horoscope/{daily,period}/calculation_request.rs importent directement C/features/horoscope. |
| API/routes.rs:39–73 | Rendu interne, explications, préparation et rendu horoscope, audit, fournisseurs et schémas. G/clients.rs:323 appelle /v1/internal/readings/render. Les requêtes HTTP interservices ne sont pas des inférences. |
| Traitements différés | W/main.rs:56–77,94–192 construit le cas d’usage, charge les modèles, lance la boucle. I/job_persistence*, lease, submission, transactions, idempotence, I/calculator_client.rs et I/mercure_publisher.rs relèvent d’Astral. Ne pas réintroduire les archives synchrones. |

Les **dix sites applicatifs** de .generate dans A sont generate_reading_use_case.rs:401,656, chapter_orchestrator.rs:1262, final_synthesis_synthesizer.rs:176, summary_synthesizer.rs:179, natal_explanations.rs:346, horoscope/daily/writer.rs:64,201, horoscope/period/writer.rs:64 et horoscope/period/quality.rs:86. Le onzième site, provider_router.rs:203, appelle le fournisseur. Ce décompte statique ne prédit pas le nombre de requêtes par prestation.

### Chemins différés et dépendances de réponse

A/integration_job_executor.rs:69–135,141–244 sélectionne quatre familles indépendamment de G. Les descripteurs horoscope aiguillent vers daily ou period. La prestation from_payload reçoit une demande de lecture déjà formée et prépare les explications sans recalcul natal. Simplified valide et lance le calcul simplifié. Full lance le calcul complet. Pour ces deux derniers, exact_calculation peut terminer le traitement dès la progression ou l’incertitude, sans génération. Le résultat prêt alimente la demande de lecture puis le résultat unifié. Conserver cette sélection et ces arrêts dans l’orchestration Astral, les textes et explications dans son module de prompts.

F7 concerne aussi un consommateur fonctionnel. A/horoscope/period/writer.rs:82–96,423–427, daily/writer.rs:220–236 et period/quality.rs:96 utilisent le motif /incomplete_details/reason de provider_metadata. Le restituer comme diagnostic technique facultatif avec repli JSON null dans Astral. Tester présence et absence sans imposer la conservation du corps brut. P/openai_adapter.rs:77,169–185,220–289 impose store=false, extrait le texte avec repli, distingue une sortie de raisonnement seul et relève entrées, cache lu, sorties et raisonnement. Protéger ces quatre mesures sans double comptage. Pour F5, A/provider_schema_compiler.rs:22–47,79–87 et P/mistral_adapter.rs:88–97 peuvent intervenir tous deux dans l’enveloppe JSON Schema. Capturer le corps complet réellement envoyé au faux serveur pour chaque mode avant de conclure à un double emballage.

### Dépendances hors Cargo

- contracts/ contient calculator (16 fichiers), common (9), integration (5), llm (23), public (3), README.md et versions.json. K et G/contracts.rs participent aux échanges. Le contrat public et le schéma envoyé au modèle ont des destinataires différents.
- A/prompt_compiler.rs:51,169,198,216 charge et assemble les modèles de texte. Les neuf fichiers sous astral_llm/prompts couvrent natal_prompter/v1 et horoscope_basic_daily_natal/v1. Des messages sont également produits en Rust, dont la réparation daily. Conserver config/natal_interpretation_profiles, config/llm_product_models.conf et les scripts de gestion dans Astral.
- PostgreSQL local interrogé en lecture seule. 11 lignes llm_provider_models, 2 llm_product_generation_policies, 4 astral_llm_projection_profiles. Cela ne mesure ni les modèles actifs ni les prestations couvertes. I/model_catalog.rs, provider_catalog.rs, canonical.rs et C/infra/db/runtime_queries/projection.rs restent propriétaires des lectures.
- Références SQL repérées dans I, regroupées par usage, préfixe llm_ omis. Modèles et règles : providers, provider_models, model_characteristics, model_usage_tiers, product_allowed_models, product_default_engine, product_generation_policies, product_prompt_profiles, interpretation_profiles, integration_services, safety_content_patterns. Exécution : jobs, idempotency_records, generation_runs, generation_steps, generation_payloads, generation_prompt_traces, generation_run_token_usages, generation_step_token_usages, generation_benchmark_usage_models, generation_benchmark_usages, protected_run_ids. Métier : natal_explanation_facts, natal_explanation_translations, chapter_evidence_exclusions, premium_evidence_policies, astrological_domains, astro_basis_roles, writing_locales, labels des aspects, objets, éléments, axes, maisons, modalités, preuves publiques, sectes et signes. Aucune table à transférer.
- I/config.rs, config_validator.rs, secrets.rs, url_validator.rs et les deux main.rs API/W chargent les réglages. scripts/sync_provider_model_catalog.py:159,299 interroge le catalogue distant hors génération. Conserver ce script administratif. Les quatre Dockerfiles sous docker/ copient le contexte Astral puis compilent un paquet à la racine. Une dépendance vers un chemin voisin invisible dans ce contexte casserait les builds. Les prompts et contrats restent des ressources applicatives.

## 3. Constats et décisions de découpage

| ID | Priorité et preuve | Risque et correction minimale |
|---|---|---|
| F1 | Haute · P/types.rs:26, provider_trait.rs et Cargo.toml | Extraire P tel quel impose D, K, T, product_code et chapter_code. Définir les types techniques dans le moteur, conserver les identifiants de prestation et de chapitre dans le contexte Astral. |
| F2 | Haute · P/fake_provider.rs:50–57,187 et dépendance de test P → A | Le simulateur fabrique des chapitres Premium. Le garder dans Astral, y compris pour le mode fake de service. Prévoir un double scripté indépendant pour les tests du moteur. |
| F3 | Haute · A/provider_router.rs:75–105,131–205,274–303, provider_factory.rs et model_capability_registry.rs | Routage, politique, persistance et transport se croisent. Astral choisit modèle, compatibilité, secours, confidentialité, circuit et budget. Le moteur réalise une tentative. Le type Custom est refusé actuellement. Aucun besoin d’ouvrir ce chemin pour extraire les trois adaptateurs. |
| F4 | Haute · G/clients.rs:149–246 et A/provider_router.rs:226–245 | Relances superposées, statut lu par préfixe dans P/types.rs, résultat incertain après expiration. Risque de double génération, non démontré en production. Conserver les règles existantes sous tests, séparer toute évolution de politique. |
| F5 | Haute · P/response_json.rs:5–39, A/provider_schema_compiler.rs:10, horoscope/daily/writer.rs:86–130 | Décodage permissif et validation métier distincts. Séparer enveloppe fournisseur, extraction JSON, conformité au contrat Astral et correction éditoriale. Préserver le comportement actuel par cas enregistré. |
| F6 | Haute · G/natal.rs, G/horoscope.rs, C/engine/application/runtime_facade_service.rs:123–175 | La prestation traverse plusieurs services. Isoler la décision du parcours, conserver les calculs et les projections publiques existantes. Sortir la construction des requêtes horoscope du module de rédaction. |
| F7 | Haute · A/raw_provider_trace.rs, prompt_trace.rs, reading_persistence.rs et P/*_adapter.rs | provider_metadata reçoit le payload entier. Risque d’exposition et de perte d’audit si déplacé. Conserver traces, masquage, prix et stockage dans Astral. Restituer les mesures disponibles sans journalisation automatique du contenu. |
| F8 | Haute · deux Cargo.lock, Dockerfiles, API et W | Divergence de résolution et risque de build non reproductible. Épingler une source accessible à la construction, contrôler les quatre images et les deux points d’injection. |
| F9 | Moyenne · A/chapter_orchestrator.rs (1 478 lignes), text_reprocessing.rs (1 507), I/canonical.rs (1 099), A/horoscope/period/writer.rs (1 069) | Modifier ces fichiers en bloc fragiliserait la certification. Isoler les points d’appel sans réécriture éditoriale. 167 fichiers Rust sous tests/ au sens large. Dans les 415 sources, zéro fichier avec #[cfg(test)], zéro fichier et zéro fonction #[test], zéro #[tokio::test]. Exception de placement hors src : P/../tests/provider_real_smoke.rs. |

## 4. Principes SOLID, DRY, KISS et YAGNI

Le trait fournisseur sépare déjà correctement les protocoles. Inverser sa dépendance au domaine et isoler la persistance du transport suffit pour l’autonomie. Mutualiser la lecture HTTP et les erreurs communes tout en conservant les formats spécifiques par fournisseur. Distinguer une tentative technique d’une nouvelle consigne éditoriale. Un seul crate externe suffit. Aucun service supplémentaire, moteur de workflows, registre universel, système de plugins ou contrat astrologique exporté.

## 5. Trajectoire

Stabiliser les scénarios, extraire le protocole et les adaptateurs, raccorder les consommateurs, puis resserrer les frontières Astral. **Première tranche fermée** : protéger les trois formats et les dix sites par fixtures locales dans tests/, sans changer les sources de production. Arrêt dès que les suites P et les parcours du lot 1 du plan sont reproductibles sans secret. Vérifier avec les commandes V1 et V2 du plan.

## 6. Gains immédiats

Utiliser le manifeste racine. Identifier séparément les tentatives fournisseur, appels de correction et reprises de jobs dans les scénarios. Conserver le calculateur sans dépendance de production vers P. Réutiliser les contrats et ports existants.

## 7. Points à vérifier en réalisation

La résolution imbriquée échoue dans les conditions testées. F8 impose de conserver le manifeste secondaire et son exclusion explicite du worker, documentées dans astral_llm/README.md:20,195 et astral_llm/RAILGUARD.md:12–21,72 et vérifiées par tests/refactor_governance_cases/mod.rs:202–230. Son retrait demanderait une décision distincte. Les tarifs, activations, délais réels, compatibilité de chaque schéma et garanties d’idempotence après expiration ne se déduisent pas du graphe. Les tester en recette isolée. Aucun verdict d’équivalence comportementale n’est donné sur la seule inspection.
