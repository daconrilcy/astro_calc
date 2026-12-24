Avancée — Les frontières du calcul commun et de la projection sont identifiées.
Blocage — Aucun. La révision finale respecte les périmètres revus.
Décision — Distinguer secteur géométrique et rôle symbolique dans le montage.

# Revue P4 · Frontières du calculateur

Statut: closed

Aucun finding ouvert

Base `d1cc005`. [Revue des résultats](../astral_calculator_refactor/REV-CALCUL-P4.md).

| Tâche | Plafond initial | Plafond revu | Raccordement supplémentaire |
|---|---:|---:|---|
| T1 | 10 | 13 | Propagation de la phase, disponibilité de la migration, profil du moteur et code du contexte |
| T2 | 7 | 8 | Déclaration de la règle et transmission des cuspides au montage natal |
| T3 | 10 | 16 | Accès aux types, montage candidat, classement lunaire, lecture des règles et contrôle des sources des chaînes |

Le second avis sur T3 limite l’enrichissement des poids aux types
effectivement protégés par une règle publiée. Les codes des quatre types
essentiels sans règle restent hors de cette série.

La migration 004 laisse les faits anciens intacts. Le contrôle de cohérence
porte sur les nouvelles écritures. Les requêtes et les conversions transmettent
déjà la valeur facultative. Les calculs communs ne consultent pas PostgreSQL.
Le profil prédictif lié à `astral_chart_calculations.calculation_profile_id`
reste distinct de l’école du calcul.

### Périmètre du premier correctif

Sur l’arbre `f4990d9`, T1 mobilise treize fichiers de production,
T2 huit et T3 quatorze. Pour contrôler la couverture des chaînes,
l’avis préalable autorise jusqu’à seize fichiers en T3. Les deux
chemins concernés sont `payload/validate/mod.rs` et, si la signature
du délégué change, `payload/validate/rulership.rs`. Ils transmettent
les positions au contrôle des maîtrises. Une chaîne et son lien peuvent
sinon disparaître ensemble sans que le contrôle le voie.

Le contrôle des références accidentelles réutilise la migration 004
et la vérification de publication. Les quinze déclencheurs, les quinze
définitions et les sept affinités de secte de `p4_a` ne disposent pas
encore de protection directe au premier examen.

### Révision finale

La correction utilise les deux passages de positions autorisés.
Les seize fichiers de T3 comprennent déjà le chargeur des profils
et le type des références. Le montage vérifie les apports et reconstruit
ses index à partir des données contrôlées. La sélection des aspects reste
dans le calcul commun. Les modules de tests ajoutés se résolvent par
les chemins ordinaires de Rust.

L’arbre `d48705e` comprend treize fichiers de production en T1,
huit en T2 et seize en T3, avec réutilisation de modules entre tâches.
Clippy 1.95.0 au seuil de mesure zéro relève un maximum de 15 pour les
fonctions modifiées. Les trois fonctions de test à 17, 19 et 23 sont
inchangées. Le contrôle de gouvernance et la revue des frontières
concluent à la conformité de la révision. Verdict **CLEAN**.
