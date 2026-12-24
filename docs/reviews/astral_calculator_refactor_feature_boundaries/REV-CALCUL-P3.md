Avancée — Le périmètre des trois tâches a reçu un avis indépendant préalable.
Blocage — Aucun. La revue indépendante valide les frontières.
Décision — Confiner l’accès natif au calcul partagé.

# Revue P3 · Frontières du calculateur

Statut: closed

Aucun finding ouvert

Verdict CLEAN sur `4ab7174744c09fd4f8f855c3328f5e73df8452f8`.

Base `b7cbf36`. [Revue des mesures](../astral_calculator_refactor/REV-CALCUL-P3.md).

| Tâche | Plafond initial | Plafond revu | Raccordement supplémentaire |
|---|---:|---:|---|
| T1 | 5 | 7 | Contexte de calcul et contrat candidat de l’horoscope introduits dans P2 |
| T2 | 6 | 7 | Vérification de la source avant réutilisation par le service natal |
| T3 | 6 | 7 | Collecte des faits du simplifié pour un instant et pour une fenêtre |

Les appels bruts à Swiss et les pointeurs restent dans l’adaptateur privé.
Le port de calcul expose des valeurs possédées. Le service natal contrôle
la disponibilité avant de restituer un thème. L’identité de la version des
faits et la reconstruction des projections relèvent de P5.

T1 et T2 modifient sept fichiers de production chacune. T3 en modifie
six, le calcul transitoire déléguant déjà au port commun. La complexité
Clippy mesurée pour la fonction de position native reste à 4.
