Avancée — Les 45 contrôles V10 passent sur les deux plateformes.
Blocage — Aucun après deux corrections et leur revue indépendante.
Décision — Contrôler chaque instant, les deux cadres de relations et les permutations.

# Revue P7 · Horoscopes

Statut: closed

Aucun finding ouvert

Base `25292d5`. Le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
documente les données de départ et les valeurs attendues de V10.
La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P7.md)
traite les responsabilités et les chemins de production.

## Revue initiale

L’arbre `4b871ae` passe V01 et V10. Les vérifications supplémentaires
du relecteur sur la construction et la validation d’un calendrier
font ressortir deux cas non couverts par ces tests.

1. R1, bloquant. À São Paulo le 4 novembre 2018, le jour commence
   à 01 h locale, soit 03 h UTC. Un constructeur qui exige minuit
   refuse une semaine dont tous les midis existent. Le correctif doit
   contrôler les bornes civiles dans les deux sens et garder le refus
   du 30 décembre 2011 à Apia, date entièrement absente.
2. R2, bloquant. À La Havane le 1er novembre 2026, minuit correspond
   à 04 h ou à 05 h UTC. Vérifier le décalage explicite de la référence
   locale et refuser une heure répétée sans ce décalage.
3. R3, important. Le quotidien reconstitue des références déjà chargées,
   déclenche le calcul natif et abandonne des aspects ensuite recalculés.
   Passer le contexte résolu au calcul temporaire partagé et conserver
   une seule énumération des paires pour chaque cadre.

Les témoins civils sont vérifiés séparément en convertissant les deux
occurrences locales par `zoneinfo` puis en exigeant le retour à l’heure
de départ par UTC. Les trois dates donnent respectivement zéro, deux
et zéro occurrence de minuit à São Paulo, La Havane et Apia.

## Première correction

La construction et le contrôle de période partagent la résolution
des bornes de chaque journée. Les dates peuvent arriver dans le
désordre. Le calcul du plan exige que l’heure locale résolue avec son
décalage corresponde à l’instant UTC. Les neuf tests de construction
et onze tests candidats passent en contrôle ciblé, y compris les
régressions de São Paulo, La Havane et Apia.

Le service partage son contexte résolu avec le calcul bloquant.
Le point d’entrée temporaire produit les positions liées au profil
sans demander les aspects intermédiaires. Le domaine énumère ensuite
les relations du ciel et du natal. Le calcul local exploite les
relations corps–angle présentes dans la géométrie du lieu.

La revue de `22aa39f` lève R2 et R3. Elle confirme le cas de São Paulo
mais maintient R1 pour la semaine du 12 au 18 octobre 1867 à Juneau.
Les sept midis ont une seule occurrence chacun. Un premier passage au
19 octobre est suivi du retour au 18. Le premier minuit du 19 tombe
le 18 à 08 h 57 min 41 s UTC. La borne attendue après le dernier
segment du 18 est le 19 à la même heure UTC. Une vérification distincte
avec `zoneinfo` confirme les deux minuits et les sept midis. La
régression doit refuser la première borne même si tous les midis
du plan s’y inscrivent.

## Deuxième correction

Le test de Juneau reproduit d’abord l’écart exact d’un jour sur
`22aa39f`. La construction et la validation utilisent ensuite la même
fonction de résolution. Elle détermine le premier instant admissible
du jour initial et la fin exclusive du dernier segment du jour final
avec la grille UTC de P6. Elle vérifie que chaque date intermédiaire
existe. Le profil de période contrôle l’ensemble des dates. Le test
accepte les sept midis après permutation et refuse la borne antérieure.

La revue indépendante rend **CLEAN** sur l’arbre
`93c6451083e8f4de4c1d30afc8f518cb2595c00c` comparé à `25292d5`.
R1 est clos. R2 et R3 restent clos. Le validateur confirme V01 sur
Windows et V10 réussit sur Windows et Linux sans aucun test ignoré.
