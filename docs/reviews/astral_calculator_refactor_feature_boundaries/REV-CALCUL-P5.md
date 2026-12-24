Avancée — Les deux produits valident les mêmes faits par un contrôle commun.
Blocage — Aucun sur la révision relue.
Décision — Garder les requêtes et le verrouillage dans l’infrastructure.

# Revue P5 · Frontières du calculateur

Statut: closed

Aucun finding ouvert

Base `6421479`. [Revue des résultats](../astral_calculator_refactor/REV-CALCUL-P5.md).

L’avis préalable sur T1 autorise treize fichiers de production au lieu
de dix. Les trois ajouts isolent le contrat dans
`application/ports/candidate_chart.rs`, rendent les faits sérialisables
dans `domain/chart_facts.rs` et vérifient la révision de base dans
`infra/db/runtime_queries/projection.rs`. Les contrôles de schéma
et les requêtes SQL restent dans l’infrastructure.

La liaison technique de 005 ne modifie ni les données publiées de
l’école ni les profils prédictifs. Le référentiel éditorial est identifié
explicitement. La même version alimente la première lecture et les
reconstructions.

La requête qui enrichit les aspects quitte la lecture des mesures pour
`runtime_queries/projection.rs`. Elle sert les deux montages. Les faits
bruts conservent leurs propres valeurs et leur ordre. Le corps d’une
lecture identifie le calcul, la ligne de la variante désigne la référence
éditoriale. Ces deux rôles sont contrôlés séparément.

### Contrôle commun de reprise

L’avis préalable sur T2 remplace `runtime/payload_freshness.rs`, absent
de l’arbre des modules actifs, par `application/chart_context.rs`.
Ce dernier vérifie la provenance et l’identité via les ports avant toute
réutilisation par les deux produits. Aucun des deux ne dépend du runtime
ni des règles internes de l’autre.

Le plafond passe de huit à neuf chemins pour inclure
`features/natal/application/snapshot_loader.rs`. Le chargeur demande
les profils de signaux par la version éditoriale liée, les maîtrises et
les dignités par la version de calcul. La voie publique historique reste
active pendant la transition prévue au plan.

Un second avis préalable porte le plafond de T2 à dix chemins.
Sur Windows, après le retour du calcul, le nettoyage d’une copie
d’éphémérides échoue avec l’erreur 32. Le fichier est encore ouvert.
La fermeture appartient à `astrology/swisseph_runtime/native.rs`, sur
le thread de l’appel et sous le verrou existant, y compris en cas
d’erreur. Le contrôle doit permettre le retrait de la copie puis
refuser toute réutilisation du calcul devenu invérifiable.

### Revue initiale

L’arbre `bbb9ae3254e73f8acf04d61e2c8c595cb83fa044` laisse une lecture
historique accessible aux nouveaux identifiants. Le contrôle complet des
faits intervient dans la construction de la lecture, après le premier
commit. La revue demande un contrôle commun accessible aux deux produits
et une séparation stricte entre les aspects mesurés et leur enrichissement.
Le contrôle des définitions de systèmes relève de la migration 005.

### Première correction

Le calcul et la lecture liée partagent la validation des faits dans
`application/chart_context.rs`. Le constructeur de la projection
réutilise le même contrôle. L’application s’appuie sur les règles
d’aspects, de maîtrise et de secteurs de P4. Le dépôt isole les
lectures historiques. La projection utilise une copie des aspects
pour porter les informations de tonalité et d’intensité.

Verdict indépendant CLEAN sur `5fd0e1a0f37b1e92a591ce897f3d036da221e488`.
Le delta final compte treize chemins de production pour T1 et neuf
pour T2. Sur les dix chemins utilisés en T2, la première correction
ramène `persisted_position_reuse.rs` à son état de départ en transférant
le contrôle commun. Le fichier Rust le plus long du lot compte 597 lignes.
Clippy 1.95 au seuil de mesure zéro donne un maximum de 13 sur les
405 mesures relevées dans les fichiers du lot. Les 57 contrôles de
gouvernance passent.
