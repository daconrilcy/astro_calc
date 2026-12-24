Avancée — Les dix-huit routes et neuf services actifs ou bêta utilisent les contrats versionnés.
Blocage — Aucun sur P9 après quatre corrections et leur relecture indépendante.
Décision — Qualifier les deux plateformes en P10 avant toute activation.

# Revue P9 · Passerelle et intégrations

Statut: closed

Aucun finding ouvert

La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P9.md)
décrit les changements de périmètre. La [recette](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
consigne les contrôles du [plan](../../cadrage/plan-corrections-calcul-astrologique.md).

Base `30cd8c5`. Les cinq tâches couvrent la transmission du natal et
des horoscopes, l’identité et les droits des clients, les prises de
travail et la bascule des appelants. Contrôler particulièrement les
lectures protégées par secret, la liaison entre demande et thème,
les prises tardives, les notifications des deux issues et le refus
des données antérieures. La répétition du retour avec les deux
générations relève de P10.

L’analyse de complexité du candidat porte sur les fonctions des
fichiers Rust modifiés. Les deux persistances de fin de génération
(44 et 39) et les deux scénarios de sources natives (30 et 18)
préexistent. Après séparation de la sonde HTTP, les trois scénarios
restant entre 16 et 20 gardent chacun un témoin cohérent. Le contrôle
local (19) relie le lieu, la base et la comparaison de la réponse.
Le jour sans preuve (16) rapproche les champs vides des trois niveaux
sur une date unique. La course (16) conserve l'ordre des deux prises
et du déblocage. Les deux orchestrateurs existants de plus de 600
lignes passent de 977 à 994 et de 1 061 à 1 069. L’ouverture de
l’audit est déléguée à un module privé. Le rédacteur de période
conserve la date en l’absence de preuve. Aucune règle astronomique
n’est introduite dans ces traitements.

## Revue initiale

Sur l'arbre `6a82534c3d51b636e406cae4959733fcbbbb829b`, le relecteur
a signalé six écarts, dont trois bloquants. Les vérifications Windows
ont donné 58 succès en V01, 21 en V12, 16 en V13a et 12 pour les
références des chapitres. V13b donne 41 succès et V13c 62. Les seules
modifications entre l'archive Linux des parcours et cet arbre sont
deux en-têtes dans le test de date. V12 et V13a passent sur Bookworm.
Le premier test de date sans secret n'atteignait pas le contrôle du
fuseau. Il passe avec les deux en-têtes sur Windows et Bookworm.
La nouvelle exécution des cibles HTTP donne 12 succès en V03, 26
en V09, 24 en V10 et 27 en V11. Le contrôle des processus de recette
sur `p9_t5_f_live` retrouve 14 jobs terminés et 98 traces liées à
13 audits. Ces vérifications laissaient subsister les cas suivants.

| Référence | Gravité | Point à corriger et à rejouer |
|---|---|---|
| R1 | Bloquant | Distinguer une fenêtre expirée, une reprise sans état et une version dépassée jusqu’à la consultation du job. |
| R2 | Bloquant | Séparer les quotas par demandeur derrière un client technique partagé. |
| R3 | Important | Retirer du catalogue la possibilité erronée de remplacer un thème par une naissance. |
| R4 | Important | Empêcher la lecture d’un audit protégé lorsqu’une réservation intervient pendant la consultation. |
| R5 | Bloquant | Refuser une progression sur un instant exact et un résultat correspondant à une autre date ou heure. |
| R6 | Important | Permettre plus de 256 reprises depuis l’interface de recette sans changer d’identité. |

## Relecture de la correction 1

La relecture indépendante de `74b1fed26654cdda293684ab47a5612c726545f5`
ferme R2 à R6. V01 donne 58 succès, V09 en donne 26, V12 en donne
24 et les trois parties de V13 en donnent 16, 44 et 65. Les 12 tests
de construction des bases astrologiques et les 5 tests du client passent.
V12 et V13a passent également sur Bookworm. Le contrôle de l’interface
compte 86 assertions. La passerelle rend cinq progressions puis les six
secondes à New York. Une demande de plus que le quota donne 429 pour le
premier demandeur. Le deuxième obtient 202. Une reprise par un tiers
donne 403. Les trois fins de reprise contrôlées rendent leurs diagnostics
au propriétaire, sans génération, **après** sauvegarde de la progression.

Deux constats bloquants restent à corriger.

- R1, D6 et AC06. Avant la première sauvegarde de progression, le marqueur
  du calcul peut déjà exister. Une panne à cet instant fait encore perdre
  le diagnostic d’expiration ou d’invalidation lors de la reprise.
- R7, D3 et AC06. La première et la dernière seconde correctes ne
  garantissent pas la couverture. Les deux consommateurs doivent refuser
  deux secondes sur trois avec la seconde centrale absente, même si la
  somme annoncée est deux. Une heure répétée peut, elle, produire deux
  intervalles réellement disjoints.

## Relecture de la correction 2

Sur l'arbre `f75fc54290b26c6b8af0fcaa94ecccd8bb56fd01`, R1 et R7 sont
clos. La seconde manquante est refusée par les deux adaptateurs après
contrôle de la validité structurelle de la réponse. Les deux intervalles
de l'heure répétée sont acceptés. Avec les processus de recette et un
verrou sur la ligne de job, les deux pertes de bail avant le premier
curseur donnent respectivement WINDOW_EXPIRED et WINDOW_VERSION_CHANGED
au propriétaire. Le jeton passe de 1 à 2, le curseur reste absent et
aucune génération n'est lancée.

R8 est bloquant pour D6, AC06 et V13c. Les 44 contrôles de V13b et les
65 de V13c réussissent mais la dernière reprise de V13c prend 55,337 s.
Le test ciblé reproduit 55,638 s. Un nouvel essai ciblé échoue après
65,51 s au total. Les trois délais de fermeture automatique PostgreSQL
des transactions et sessions sont désactivés. Le traçage, limité à la
copie isolée sans journalisation des paramètres, montre le déroulement
suivant le 24 décembre à 23 h 16 UTC.

1. À 50,959 s le calculateur valide son bloc.
2. À 51,017 s la session 27659 commence une transaction. Le test
   interrompt le worker avant la première progression enregistrée.
3. À 51,022 s la session 27657 récupère le job. À 51,024 s la
   session 27659 réutilisée écrit le délai de reprise dans la
   transaction restée ouverte. Le verrou observé correspond à son
   numéro de transaction 47400.
4. La session 27658 cherche un job disponible avec `SKIP LOCKED`.
   Elle évite la ligne à chaque tentative. Augmenter le délai du
   test ne garantit aucune libération du verrou.

La correction doit empêcher le retour d'une connexion dans cet état,
puis démontrer la prise immédiate après récupération et la visibilité
de la ligne depuis une connexion indépendante.

## Relecture de la correction 3

Sur `0abc27438b29776258c4dc2421063981f4982727`, le relecteur confirme la
protection des transactions de bail. Le témoin interrompu passe dix fois
sur deux bases, soit 50 jobs avec un jeton final égal à deux. En mesurant
de la soumission à la réponse terminale, les maxima sont de 1,477 s pour
les 20 expirations, 1,991 s pour les 20 invalidations et 1,261 s pour
les 10 marqueurs purgés. Les deux contrôles d'annulation passent.
La première tentative sans URL de Mercure a échoué sur les quatre tests
qui exigent le hub. Avec le hub et le jeton de recette, V13b donne
45 succès sur Windows. V13c donne 66 succès sur chacune des deux
plateformes. La commande ne lance pas l’export manuel de schémas.
Les 14 jobs attendus de la recette en processus terminent. Les cinq
échecs délibérés ne déclenchent aucune génération.

R8 reste ouvert. Lors d’un natal complet, l’écriture du cache
d’explications peut être abandonnée quand le worker perd son bail.
Cette opération partage avec les jobs le pool de connexions du worker.
Protéger l’ouverture de sa transaction et démontrer la prise après
annulation sur ce même pool. La vérification doit observer la
transaction ouverte avant de l'interrompre.

## Relecture de la correction 4

Verdict indépendant **CLEAN** sur l'arbre
`8574b259ff41ba221afe75ce07e4f1ffac70ba12`, base `30cd8c5`.
R1 à R8 sont clos. Le test du cache ajouté à la seule révision C3
reproduit la réutilisation incorrecte du même processus PostgreSQL.
Sur C4, le remplacement est vérifié après observation de l'ouverture
réelle de la transaction. V13c donne 67 succès sur Windows comme sur
Bookworm, dont 20 tests de jobs sur chaque cible. Les dix répétitions
du test d'interruption du cache passent.

Les 181 chemins Rust modifiés donnent 2 536 mesures Clippy pour la base
et 2 561 pour la correction finale, avec le même outil 1.95 et seuil
de mesure zéro. En complément des scénarios cités plus haut, le test
`quota_isolation` (16) rapproche les refus par taille et par nombre
avec l’admission d'un autre demandeur. Aucun nouveau dépassement de 20.
Quatre corps sans score mesuré sont identiques ligne à ligne entre
les deux révisions. Ce sont `validate_period_evidence_keys`,
`is_full_reading_request`, `moon_rejects_planetary_file_outside_root`
et `cli_without_swiss_refuses_calculation`.
