Avancée — Les quatre tâches de P7 respectent leurs frontières revues.
Blocage — Aucun sur la révision relue.
Décision — Garder les calculs des relations dans le module astrologique commun.

# Revue P7 · Frontières des horoscopes

Statut: closed

Aucun finding ouvert

Base `25292d5`. Les constructeurs valident le plan civil. Le service
contrôle le thème de naissance et les références. Le domaine calcule
les secteurs et relations à partir des instants validés. Les deux vues
reçoivent les faits identifiés avant leur sélection. Le thème temporaire
du Premium est distinct du thème de naissance.

## Ajustement proposé avant extension

- T1 de six à sept chemins de production. Ajouter uniquement
  `C/application/ports/horoscope_builder.rs`. Le modèle SQL sélectionne
  déjà `horoscope_services.time_slot_profile_code`. Le port perd ce code,
  ce qui oblige actuellement le constructeur Premium à inscrire
  `daily_2h_slots` en dur. Les lignes en base donnent également
  `daily_3_slots` et `daily_single_slot` pour Basic et Free. Transmettre
  la valeur et vérifier la concordance du code fourni avec le service,
  en gardant la forme de l'ancien contrat le temps de la transition.
- T3 de trois à quatre chemins de production. Ajouter uniquement
  `O/mod.rs` pour réexporter les types des vues horaires et journalières
  depuis la façade de la fonctionnalité. Un adaptateur de recette ou
  de P8 doit pouvoir nommer ces types sans ouvrir les modules privés.
  Aucun nouveau chemin HTTP ni accès à la base.

L’avis indépendant sur `25292d5` accepte T1 à sept chemins après
contrôle de la requête SQL et du modèle. La valeur de Premium vient
du catalogue. L’absence historique de code pour Basic et Free ne doit
pas masquer un code explicitement divergent. T3 reste à trois chemins
tant qu’aucun consommateur identifié n’exige un type nommé.

### Découpage de la projection

Après formatage, les 330 lignes de `O/daily.rs` passent à 658 avec le
calcul commun et la sélection. La version antérieure y reste nécessaire
aux clients jusqu’à P9. Porter le plafond de T3 à quatre pour ajouter
uniquement `O/daily/projection.rs` à la place du réexport envisagé.
Cet enfant privé porte la projection des faits vers les créneaux
et instantanés, le classement des relations et les contrôles d’identité.
Le calcul des positions conserve son module et son sens de dépendance.
Les trois chemins de T4 ne changent pas.

Un essai de répartition dans les fichiers existants laisse 567 lignes
au quotidien et 564 à la période. Il place une partie de la projection
commune dans la période et ne laisse que 33 lignes pour le raccordement
du quotidien aux géométries locales. Le découpage proposé regroupe cette
responsabilité et évite que le quotidien dépende de la vue de période.

L’avis indépendant accepte cette révision de T3 à quatre chemins,
sans modification de la façade. Il a constaté les dépendances mutuelles
de l’essai intermédiaire entre les deux vues. Vérifier leur suppression
et la taille de chaque module sur le candidat.

## Responsabilités de la réalisation

| Tâche | Chemins de production et responsabilités |
|---|---|
| T1 | Les trois fichiers de construction, le contrat et le service d’horoscope, le port de catalogue et son dépôt. Le service vérifie le thème et le plan civil avant calcul. |
| T2 | `astrology/transits.rs` réutilise la résolution des orbes et les mesures de phase de P4. Les positions et les cuspides du thème natif sont en lecture seule. |
| T3 | `daily.rs`, `period.rs`, `contracts.rs` et `daily/projection.rs` regroupent les faits par date, instant et code. La projection utilise les extrémités des relations. |
| T4 | Le service résout le lieu et la domification. `application/transient_chart.rs` demande la géométrie à l’adaptateur d’éphémérides. `daily.rs` la rattache au bon créneau. |

Le calcul et le profil d’origine restent contrôlés via les ports
de P5. Aucun accès SQL dans les vues. Les consommateurs antérieurs
restent isolés de cette génération jusqu’à la bascule prévue en P9.

## Revue et correction des responsabilités

Sur `4b871ae`, le relecteur confirme les quatre plafonds et relève
l’appel direct du moteur par le quotidien. Le contrôle automatique
historique ne regardait que les services. Le passage par un contexte
partagé et par `application/transient_chart.rs` doit aussi s’appliquer
au calcul des positions du ciel sans maisons. Les tests de V10
vérifient ensuite les paires et leur séparation du thème temporaire
local. Les deux corrections civiles relèvent des chemins de T1.

Sur `93c6451`, le service partage son contexte par `Arc`. Le quotidien
délègue à `transient_chart` la production des positions temporaires.
Les chemins de production comptent respectivement 7, 1, 4 et 3
fichiers par tâche, dont certains communs. Le plus grand en compte
584 lignes. Le test HTTP historique passe de 983 à 709 lignes.
Clippy 1.95 au seuil de mesure zéro sur les deux paquets et toutes
leurs cibles rapporte un maximum de 15 sur les chemins modifiés.
Une absence de diagnostic n’est pas assimilée à une mesure. Revue
indépendante **CLEAN** après deux corrections.
