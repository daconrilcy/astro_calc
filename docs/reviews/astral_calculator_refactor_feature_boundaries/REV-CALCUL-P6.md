Avancée — Les frontières du calcul commun, des produits et du stockage sont vérifiées.
Blocage — Aucun sur la révision relue.
Décision — Séparer le calcul à un instant de la fusion ordonnée des intervalles.

# Revue P6 · Frontières des fenêtres

Statut: closed

Aucun finding ouvert

Base `9ec45fa`. Le lot suit le [plan](../../cadrage/plan-corrections-calcul-astrologique.md).

### Proposition avant extension

T2 prévoit cinq fichiers, le module commun, sa déclaration, deux
adaptateurs simplifiés et le service natal. Le contrat D3 demande la
fusion de séries discrètes, des arcs déroulés, des extrema et des
causes de variation des scores. Chaque représentation a ses propres
invariants lors de la reprise à une frontière de bloc.

Porter le plafond à sept chemins pour permettre les deux enfants
`astrology/uncertainty/series.rs` et `astrology/uncertainty/instant.rs`.
Le premier porte la fusion de mesures et d’états adjacents. Le second
extrait les états d’un instant depuis les faits et les preuves P4.
Le parent vérifie la succession des instants et constitue le résultat.
La frontière du calcul reste pure. Les adaptateurs fournissent les
faits et preuves sans import des produits depuis le calcul commun.

T3 conserve sept chemins. La description, la migration 006, le port,
le dépôt et leurs deux déclarations en occupent six. Le contrôle
`infra/db/runtime_queries/projection.rs` exige littéralement 005.
Le septième chemin actualise ce contrôle pour que la nouvelle
installation soit reconnue.

L’avis indépendant sur la base `9ec45fa` accepte les deux enfants
de T2 et le septième chemin de T3 avant intervention. La validation
de chaque résultat relève de V09 et de la revue de la réalisation.

### Contrôle préalable à la migration

L’examen de `scripts/import_json_db_to_postgres.py` montre que
`reference_checks(strict=False)` vérifie les noms de toutes les tables
JSON avant d’exécuter les migrations, sauf les deux ajoutées par 003.
Déclarer la table des fenêtres sans adapter ce contrôle ferait échouer
la montée avant l’exécution de 006 sur une instance 005 authentique.
La proposition porte T3 de sept à huit chemins pour ajouter ce seul
script. Exclure la nouvelle table du contrôle antérieur à sa création
et l’exiger au contrôle final, y compris à la vérification d’une
instance déjà en 006. Rejouer aussi les témoins historiques de V02.

### Preuves sans lieu

Le calcul P4 dans `features/natal/payload/build/dignities.rs` détermine
les dignités essentielles, puis exige une hauteur du Soleil pour les
dignités accidentelles. Sans lieu, l’appel échoue alors que la première
partie est applicable. Le constructeur de `build/mod.rs` exige aussi
les douze cuspides. Pour éviter la duplication ou un lieu de substitution,
la proposition porte T2 de sept à neuf chemins. Extraire la partie
essentielle dans le premier fichier et assembler les preuves intrinsèques
dans le second, avec les mêmes références de phase lunaire. Garder la
validation intégrale du thème local. Contrôler l’égalité des éléments
intrinsèques des deux calculs sur le même instant et le refus de toute
géométrie inventée.

L’avis indépendant sur `9ec45fa` accepte les deux extensions avant
intervention, soit neuf chemins pour T2 et huit pour T3. Il demande
un contrôle croisé avec et sans lieu et le rejet d’une instance 006
privée de la table des fenêtres.

### Contrôles de progression

T4 atteint 602 lignes avant mise en forme dans
`application/window_calculation.rs`. Le pilote y côtoie le contrôle
des segments, la reprise des agrégats, le travail synchrone d’un bloc
et l’assemblage du résultat. Porter le plafond de neuf à dix fichiers
pour extraire `application/window_calculation/progress.rs`. Cet enfant
conserve la vérification du préfixe confirmé, le calcul borné et la
distinction entre progression et résultat complet. Le pilote reste
responsable du contrôle d’accès, des versions et de la capacité.
Les cinq chemins HTTP et les deux chemins de composition runtime
restent inchangés dans le périmètre.

L’avis indépendant sur la base `9ec45fa` accepte cette extraction avant
sa réalisation. Le service possède la décision de reprise et l’enfant
vérifie que les segments agrégés décrivent exactement le préfixe confirmé.
Les transactions SQL, le calcul Swiss et les réponses HTTP restent séparés.

### Bornes civiles pendant une répétition horaire

Sur `40b2248`, la préparation commune dans `application/chart_context.rs`
impose une correspondance UTC unique à chaque borne d’intervalle avant
le parcours de T1. À New York le 3 novembre 2024, une borne à 01 h 15
peut désigner deux instants. Cette exigence écarte les deux occurrences.
La proposition porte T1 de trois à quatre fichiers pour adapter cette
seule préparation. Conserver les contrôles d’un instant déclaré, d’une
date supprimée et de l’inclusion dans l’intervalle. Laisser au parcours
de T1 la détermination des segments pour les bornes non univoques.
Vérifier la réponse HTTP et le maintien du refus des instants ambigus
sans décalage explicite.

L’avis indépendant sur `40b2248` accepte ce quatrième chemin de T1
avant intervention. Il demande un témoin HTTP des deux segments,
du refus d’un instant déclaré ambigu et d’une date supprimée.

### Première correction de la frontière applicative

V01 signale sur `40b2248` un import de produit dans
`application/window_calculation/progress.rs`. Le pilote de fenêtre
doit connaître les opérations disponibles par un port. La composition
du runtime relie ce port au service natal et à la présentation simplifiée.
Le test de gouvernance existant reste inchangé.

Sur `c379041`, la compilation de toutes les cibles et les 57 tests
de gouvernance passent. La revue indépendante confirme la suppression
de la dépendance vers le produit. Sur les 41 fichiers Rust du lot, le
maximum est de 599 lignes dans `chart_context.rs` (597 auparavant)
et de 570 pour un nouveau fichier. Le maximum de complexité observé
par Clippy est de 12 pour les fonctions signalées dans les chemins
touchés, seuil de mesure à zéro.

Sur `063e7a1`, la deuxième revue de correction relève 600 lignes dans
`chart_context.rs` et 584 pour le pilote de fenêtre. La compilation
Clippy des deux paquets et de toutes leurs cibles donne un maximum de
14 sur les occurrences mesurées dans les chemins touchés.

### Relecture finale

Verdict indépendant **CLEAN** sur l’arbre
`1a7fd8288fc68f0f98e6a3240db204d3bbafb884` comparé à `9ec45fa`.
Le port de préparation distingue la saturation du résolveur, l’échec
de sa tâche et le rejet d’une entrée. La barrière de test nécessite
`test-utils` dans les dépendances de développement. La compilation de
la bibliothèque HTTP hors tests et les 57 contrôles de gouvernance passent.

Les quatre tâches comptent respectivement 4, 9, 8 et 10 chemins de
production, extensions préalables comprises. Les 41 fichiers Rust
concernés, tests inclus, respectent la taille maximale. Le maximum est
de 600 lignes dans `chart_context.rs` et de 584 pour le nouveau pilote.
La mesure Clippy donne un maximum de 14 dans `calculate_inner`. Le
contrôle couvre les deux paquets et toutes les cibles, fonctionnalités
`swisseph-engine,test-utils` et seuil de mesure à zéro. Il porte sur
les fonctions pour lesquelles Clippy produit un score.
