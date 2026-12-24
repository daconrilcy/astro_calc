Avancée — Les installations et l’isolement des écoles ont été exercés.
Blocage — Aucun. Le relecteur a clos P2-R1.
Décision — Vérifier les trois entrées candidates avant de modifier les mesures.

# Revue P2 · Écoles et règles

Statut: closed

Aucun finding ouvert

Base `1e2352f`. Le [suivi des contrôles](../../BASIC_PAYLOAD_IMPLEMENTATION.md)
décrit la comparaison du contenu et du schéma, la conservation de l’historique
et l’échec atomique en cas de brouillon divergent.
La [revue des frontières](../astral_calculator_refactor_feature_boundaries/REV-CALCUL-P2.md)
précise les responsabilités et l’extension approuvée du périmètre.

V02 vérifie notamment que le même Soleil et le même Mercure produisent des
décisions différentes quand les limites des deux écoles diffèrent. Le test
vérifie séparément le contexte, la priorité, les identifiants, les classes,
l’inversion en ciel à ciel et la direction du transit.

La revue initiale de `7b3c2b46` a relevé P2-R1, bloquant. La publication
pouvait verrouiller des identifiants fractionnaires, des champs obligatoires
vides ou des nombres dépassant la capacité de lecture du calculateur.
Les contrôles nominaux avaient réussi, dont 424 tests en 87,21 s pour
le bloc 16 sous Windows.
La première correction contrôle les champs du modèle avant verrouillage et
exerce la publication d’un brouillon valide après les tentatives rejetées.

La revue de `948c2d64` a maintenu P2-R1 pour deux seuils distincts en
double précision mais confondus au décodage. La deuxième correction active
la conversion fidèle du JSON et compare les deux valeurs après publication
et lecture par le port applicatif.

La revue indépendante a rendu CLEAN sur la correction 2, arbre
`3b4368cc8d902e92e7aca956272a3a705dc1c595`. V01, V02 et V05 réussissent.
Le bloc 16 sous Windows compte 424 tests réussis en 101,97 s.
