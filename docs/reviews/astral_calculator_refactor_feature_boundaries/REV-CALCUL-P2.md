Avancée — Les responsabilités de publication et de résolution sont séparées.
Blocage — Aucun. Les deux corrections conservent les frontières prévues.
Décision — Conserver les contrats publics en place pendant la transition.

# Revue P2 · Frontières du calculateur

Statut: closed

Aucun finding ouvert

Revue indépendante CLEAN sur `3b4368cc8d902e92e7aca956272a3a705dc1c595`.

Base `1e2352f`. [Revue générale](../astral_calculator_refactor/REV-CALCUL-P2.md).

| Tâche | Fichiers de production | Responsabilité |
|---|---:|---|
| T1 | 12 sur 12 | Huit fichiers de référence, une migration, l’importeur, la vérification de disponibilité et le réglage de précision du décodeur JSON. |
| T2 | 9 sur 9 après avis indépendant | Le domaine porte les types. Le port est applicatif. Le dépôt délègue au chargeur SQL. Le classement reste sous `astrology`. |
| T3 | 8 sur 8 | Les entrées natales et d’horoscope conservent les paramètres de la demande. L’application contrôle la précision et la cohérence du thème lié. |

Avant le développement de T2, l’extension de sept à neuf fichiers a reçu
un avis indépendant favorable. Elle couvre le réexport des types dans
`domain/mod.rs` et l’implémentation du port dans `infra/db/reference_repository.rs`.
Le dépôt garde son champ de requêtes privé.
