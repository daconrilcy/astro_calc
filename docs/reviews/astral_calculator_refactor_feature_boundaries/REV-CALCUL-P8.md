Avancée — La lecture vérifiée des faits fonctionne sans la sélection éditoriale.
Blocage — Aucun après deux corrections et leur revue indépendante.
Décision — Vérifier la capacité du moteur avant de l’annoncer.

# Revue P8 · Frontières des réponses de calcul

Statut: closed

Aucun finding ouvert

Base `c6dcaf7`. Voir le [plan](../../cadrage/plan-corrections-calcul-astrologique.md)
et le [contrat D5](../../cadrage/contrat-corrections-calcul-astrologique.md).

## Extension proposée pour T1

Les huit chemins du plan comprennent le bloc de faits et sa déclaration,
la réponse et la façade, la construction natale, les deux adaptateurs
simplifiés et l’assembleur de sélection. Conserver l’assembleur de
projection existant inchangé et porter le plafond de huit à onze
chemins de production pour permettre quatre interventions liées.

- `N/application/natal_calculation_service.rs` doit fournir le résultat
  avant sélection à partir des données et paramètres déjà préparés.
- `N/application/workflow.rs` appelle actuellement la projection
  systématiquement après le premier commit. Permettre l’arrêt après
  la relecture vérifiée des faits et la constitution des preuves.
- `N/application/reuse_policy.rs` doit partager les contrôles de portée,
  identité et provenance de la relecture avec le chemin de projection,
  sans appropriation d’un calcul par un autre demandeur.
- `S/application/simplified_natal_service.rs` permet au service simplifié
  de charger son catalogue et d’appliquer ses limitations aux faits
  déjà calculés, sans recalcul sur le profil par défaut ni emprunt
  des détails internes du produit natal.

Les points d’entrée de production restent inchangés à ce stade. Un
échec de rendu ne doit pas interdire la lecture autorisée des faits.
Le chargement d’une donnée nécessaire aux faits reste obligatoire.
La façade utilise les opérations des services par leurs types publics.

Avis préalable favorable à onze chemins sur `c6dcaf7`. Les preuves
doivent partir des aspects persistés sans enrichissement éditorial.
Vérifier la disponibilité sans rendu, le refus inter-client, les
variations et les limites propres au simplifié. Les routes et la CLI
restent affectées à T2 et T3.

## Complément T1 et préparation du périmètre T2

Le chargeur de P5 appelle encore `basic_payload_catalog` pour accéder
aux facteurs, ce qui impose les définitions de sélection et les
libellés même à une lecture de faits seuls. Porter le plafond de T1
de onze à seize chemins en incluant les cinq suivants.

- `N/application/snapshot_loader.rs` sépare le choix de chargement.
- `C/application/ports.rs`, `C/infra/db/catalog_repository.rs` et
  `C/infra/db/runtime_queries/catalog.rs` isolent l’opération de lecture
  des références de calcul avec les mêmes requêtes et validations.
- `C/engine/facts_dictionary.rs` regroupe la résolution des références
  dans le dictionnaire, dont les systèmes et la secte. La séparation
  préserve la limite de taille du module de sérialisation.

Pour T2, les quinze chemins incluent dix schémas, le registre de
versions, OpenAPI et trois modules HTTP. Porter ce plafond à vingt-deux
pour intégrer les sept chemins suivants une fois T1 vérifiée.

- `H/{app,state}.rs` partagent le service de fenêtres et ses limites
  entre les chemins. Le routeur de recette reste isolé jusqu’à P9.
- `H/routes/{candidate,natal,horoscope}.rs` portent les contrôles
  de contrat et les adaptateurs de calcul. Le routeur existant
  approche déjà de la limite de taille.
- `H/error.rs` unifie les diagnostics de structure et de progression.
- `C/engine/application/runtime_facade_service.rs` expose l’accès
  aux horoscopes P7 à travers la façade déjà utilisée par le serveur,
  sans accès aux dépôts depuis les adaptateurs.

Les limites de corps, de durée et d’accès s’appliquent aux deux
familles de chemins. Les lecteurs actuels conservent leur routeur
jusqu’à la bascule coordonnée. Aucun profil implicite en candidat.

Avis préalable favorable à seize chemins T1 sur `c6dcaf7`. Les
références de calcul restent obligatoires. Tester la panne propre au
rendu et adapter le double du port dans les tests de relecture.
Avis préalable favorable au plafond de vingt-deux chemins T2 après
vérification de T1. Contrôler le décompte effectif et la reprise
après redémarrage, sans extension des ports de fenêtres à ce stade.

## Sens des dépendances de T1

L’assembleur géométrique de P4 est réutilisable tel quel. Le
réexport des types simplifiés dans `S/mod.rs` remplace donc
`N/payload/build/mod.rs` dans le décompte. Les produits retournent
des données contrôlées. La façade se charge de leur sérialisation,
afin d’éviter un cycle entre les produits et `engine`.

Le premier brouillon local du service natal comptait 612 lignes
avant redistribution des responsabilités, contre 466 à la base.
Porter si nécessaire le plafond de seize à dix-huit
chemins de production et limiter la séparation à deux modules enfants.

- `N/application/natal_calculation_service/candidate.rs` regroupe le
  résultat vérifié et les opérations du service nécessaires aux faits.
- `C/engine/application/runtime_facade_service/candidate.rs` réalise
  le branchement des réponses et la préparation de leur dictionnaire.

Le double du port dans `tests/natal_reuse_policy_tests.rs` dépasse
déjà mille lignes à la base. Limiter le changement à sa conformité
au port, sans ajouter de scénarios à cette cible.

Avis préalable favorable à la substitution à seize chemins, avec
extraction autorisée pour chacun des deux modules uniquement si la
mesure après mise en forme l’exige. Conserver les modules enfants
privés et les réexports limités aux interfaces consommées.

Décompte T1 de dix-sept chemins. Le service natal mis en forme
atteignait 623 lignes. L’extraction du seul enfant du service natal
ramène le parent à 382 lignes et regroupe 252 lignes dans l’enfant.
La façade reste sous le plafond. La forme publique des faits est
construite dans `engine`, à partir du même calcul vérifié. Le service
simplifié reçoit les positions ou un résumé et sélectionne les seuls
signes admis. La vérification inclut les 57 tests de gouvernance,
les 21 de relecture et les quatre scénarios V11 de T1.

## Identité de l’enveloppe de T2

Porter le plafond de T2 de vingt-deux à vingt-trois chemins en
incluant `C/application/window_calculation.rs`. Le service de P6
compare déjà l’empreinte de la demande et du produit, mais ignore
les paramètres d’enveloppe ajoutés à T2. Une reprise avec le même
secret et un niveau de projection différent doit donc renvoyer un
conflit 409 avant toute avance. Inclure les paramètres de l’enveloppe
validée dans l’identité du travail. Garder la portée authentifiée,
la clé, le secret et les quotas indépendants de ce corps. Conserver
le parcours interne de P6 par délégation sans seconde implémentation,
sans changement des tables, du port de stockage ni de la politique
de progression. Tester le corps altéré puis la reprise originale.

Avis préalable favorable à ce seul chemin supplémentaire. Comparer
les droits avant l’identité du corps et vérifier que le curseur reste
inchangé lors du refus. Distinguer une authentification absente, un
secret de reprise erroné et une demande incompatible avec le thème
lié. Ce dernier diagnostic ne révèle aucune donnée du thème.

## Contrat d’horoscope consommé par la façade de T2

V01 détecte une spécialisation de la façade sur le service concret
d’horoscope. La corriger en ajoutant `O/application/mod.rs` et
`O/application/candidate.rs`, soit vingt-cinq chemins au lieu de
vingt-trois. Le module existant expose la capacité, son enfant
l’implémente en réutilisant le contrôle du thème lié et les deux
calculs de P7. Le service existant compte déjà 582 lignes. La
façade conserve uniquement la dépendance au contrat, la traduction
des résultats et la délégation. Rejouer le test de gouvernance
sans en modifier les interdictions et comparer les deux lectures
HTTP pour chaque parcours d’horoscope.

Avis préalable favorable à vingt-cinq chemins. Préserver la capacité
historique durant P8 et vérifier le refus de thème incompatible.
La règle sur les consommateurs internes continue de s’appliquer
aux appels du calculateur. Les déclarations de préfixes restent
dans le routeur. Le test de parité et le schéma des instructions de
reprise ont besoin de citer les deux familles de chemins et sont
identifiés individuellement dans le contrôle de gouvernance.

## Préparation des capacités de T3

La requête `default_reference_version_id` exclut explicitement les
révisions possédant des profils de calcul. Sur la recette 006, elle
retourne le brouillon 1 alors que les deux écoles sont publiées sur
la version verrouillée 2. La CLI du bloc V04 ne reçoit pas d’ID
de référentiel. Elle doit résoudre la version par l’école demandée
et refuser une ambiguïté. La découverte HTTP doit lire les mêmes
révisions et les systèmes réellement utilisables.

Porter le plafond de T3 de huit à treize chemins de production.

- `C/infra/db/runtime_queries/reference/profiles.rs` et
  `C/infra/db/reference_repository.rs` fournissent aux deux points
  de composition la liste des profils publiés avec leurs versions
  et les systèmes disponibles. Ne pas élargir le sélecteur historique.
- `H/routes/candidate.rs` reçoit le contrôle de capacité du routeur
  candidat défini à T2, sans duplication dans le routeur historique.
- `H/Cargo.toml` permet une compilation sans Swiss du serveur en
  conservant la fonctionnalité native par défaut. La dépendance
  actuelle l’impose même avec `--no-default-features`.
- `C/engine/mod.rs` réexporte explicitement le contrat partagé entre
  le binaire et le serveur si nécessaire. Les contrôles de calcul
  restent dans les services et le SQL dans les dépôts.

Tester les deux ensembles de fonctionnalités en commandes séparées
pour éviter l’unification des fonctionnalités par Cargo. Le statut
sans Swiss et la validation sémantique doivent rester cohérents avec
le refus de calcul, sans persistance.

Avis préalable favorable à treize chemins après validation de T2.
Le réexport dans `engine` reste conditionné à un appel effectif.
Rejouer B dans les deux écoles avec Swiss, puis contrôler le refus
sans Swiss et sans écriture sur une compilation distincte.

## Vérification de la géométrie à la validation de capacité

La sonde géocentrique seule ne détecte pas un refus natif de maisons
à Tromsø. Remplacer les deux chemins de T3 non utilisés
`C/engine/request.rs` et `C/engine/mod.rs` (déjà modifié pour T1)
par `C/astrology/swisseph_runtime.rs` et `C/astrology/ephemeris.rs`.
Conserver le plafond de treize. Rendre la seule sonde existante des
maisons disponible avec Swiss et réutiliser le traducteur de système
du moteur. Le code natif et la sélection du système restent dans
l’adaptateur Swiss. Les autres sondes de test restent conditionnelles.
Contrôler au même instant le refus de Placidus et le succès des
maisons par signe entier, sans persistance lors de la validation.

Avis préalable favorable à la substitution, sous réserve que la
conversion vers le code natif reste interne à l’adaptateur et que
la version sans Swiss fournisse un diagnostic cohérent. Les
changements de `engine/mod.rs` restent attribués à T1.

## Séparation des contrôles de calcul et de lecture

La première revue relève que la requête de liaison de P5 exige la
conformité du catalogue éditorial entier avant toute relecture de
faits. Une modification de libellé dans la table publique invalide
la liaison de rendu. Le premier essai T1 substituait une table via
le chemin de recherche, sans modifier la table publique consultée
par la fonction SQL de contrôle.

Porter le plafond de T1 de dix-huit à vingt et un chemins, soit
quatre ajouts aux dix-sept chemins utilisés, en conservant la
migration 005 et l’identité des données.

- `C/application/ports/candidate_chart.rs` et
  `C/infra/db/calculation_repository.rs` distinguent la vérification
  des références du calcul de celle qui précède un rendu.
- `C/infra/db/runtime_queries/calculation/{reads,writes}.rs`
  conservent les contrôles du profil, de la version et des données
  nécessaires au calcul, y compris les systèmes, à l’insertion
  et à la relecture. Le contrôle intégral du catalogue reste
  obligatoire pour les opérations de rendu.

Aucune modification de la base ni du format de stockage. Rejouer
V08, notamment la modification des trois systèmes. Dans une recette
dédiée, rendre indisponible une référence éditoriale puis vérifier
qu’un rendu échoue et que les faits restent disponibles, à la
première demande comme à la relecture. Couvrir les fenêtres et
la CLI. Les contrôles de capacité des horoscopes réutilisent
les adaptateurs authentifiés du quotidien et de la période sans
ajouter de chemin de production.

Avis préalable favorable à vingt et un chemins. Si la mise en forme
du module `reads.rs` (553 lignes à la base) impose une extraction,
accepter un vingt-deuxième chemin limité à son enfant
`reads/fact_binding.rs`. Conserver le contrôle complet aussi lors
de la réutilisation d’une projection déjà enregistrée.

Décompte après correction de R2, vingt-deux chemins pour T1.
Les 557 lignes de `reads.rs` et les 47 lignes de la vérification
factuelle dépasseraient ensemble 600 lignes, même sans les deux
déclarations de module et d’import. Le contrôle réside dans l’enfant
privé `reads/fact_binding.rs`. La comparaison porte directement
sur dix-huit tables utiles au calcul. Elle conserve les identifiants
de publication, la version de liaison et le contrôle des systèmes
sans interroger les tables de libellés. La lecture des aspects
enrichis et celle d’un rendu en cache exigent encore la vérification
du catalogue de rendu complet.

Les autres corrections restent dans les chemins des trois tâches.
L’admission commune du service de fenêtres fournit les autorisations
aux adaptateurs. Les validations des deux horoscopes réutilisent
leurs opérations transitoires avec la portée authentifiée.

## Deuxième correction de R2

L’arbre `47b3599` distingue les contrôles de validité. Le chargement
du dictionnaire lit toutefois les poids de signal en service. Les
valeurs de ces poids sont déjà présentes dans l’instantané immuable
de 005. Sur la recette, cette liaison contient les quatorze profils
de signal, dix affectations de nature, douze profils de signe,
douze jeux de mots-clés et trois modalités de maison.

Porter le plafond de T1 de vingt-deux à vingt-cinq chemins.
Ajouter `C/infra/db/runtime_queries/reference.rs` et son enfant
`reference/facts.rs` pour séparer les lectures de l’instantané.
Le port de T1 est déjà couvert. Ajouter à son périmètre le relais
`C/infra/db/reference_repository.rs` (598 lignes, déjà utilisé en T3).
Autoriser un vingt-sixième chemin, l’enfant `reference_repository/facts.rs`,
si la mise en forme du relais l’impose.

Avis préalable favorable sur `47b3599`. Identifier l’instantané
par la version publiée et sa liaison de projection. Garder les
contrôles des paramètres de calcul, de la provenance et des systèmes
en service. Conserver le contrat factuel et la vérification éditoriale
complète lors du rendu, même en cas de réutilisation. Aucun changement
de format ou de schéma de base. Vérifier V08, V09 et V11, un poids
altéré et l’indisponibilité des profils de signal.

L’implémentation du port existant sort du fichier de 598 lignes
pour accueillir l’opération supplémentaire sans franchir 600 lignes.
Les deux enfants restent privés. Les doubles de
`calculation_reference_loader_tests.rs` et de
`natal_reuse_policy_tests.rs` exposent explicitement l’opération.
Le décompte final de T1 est de vingt-six chemins. Les objets des
versions publiées proviennent de la liaison contrôlée. Les métadonnées
des maisons, des axes et des affinités de secte passent également
par cette lecture. La comparaison directe avec les tables de calcul
porte maintenant sur les quatorze autres sources, dont les trois
systèmes vérifiés par V08.

## Revue finale

CLEAN sur `29e9b4f070f59517383a0e079e67b6e3db32f3bc`. Les plafonds
finaux T1, T2 et T3 sont respectivement de 26, 25 et 13 chemins,
certains communs aux tâches. Les modules de production ont au plus
600 lignes. Le double de relecture existant passe de 1 087 à 1 114
lignes pour les deux opérations de port. Aucun scénario n’y est ajouté.

Clippy sur les deux paquets et toutes les cibles avec seuil de mesure
à zéro termine avec le code 0. Le contrôle historique de disponibilité
passe de 17 à 18. L’attente du travail natif confié à Tokio évite de
bloquer le traitement asynchrone et conserve le diagnostic global.
Les deux gestionnaires historiques des horoscopes restent à 16.
Les autres fonctions modifiées sont à 15 au plus. Les 57 contrôles
de gouvernance passent sans autoriser d’import entre produits.
